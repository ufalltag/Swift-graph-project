//
//  comparison.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-15.
//

use super::*;
use crate::{
    codex::{login, State as Account},
    graph::read_json_lines,
};
use std::{fs, io::BufReader};

async fn isolated(
    client: &Client,
    prompt: &str,
    cwd: &Path,
    discovery: Option<(&Path, &Path, i64, bool)>,
) -> (String, String) {
    let mut params = policy::parameters(client, cwd, "swift_graph_broad", json!({"enabled":false}))
        .await
        .unwrap();
    params["config"]["mcp_servers"]
        .as_object_mut()
        .unwrap()
        .remove("swift_graph_broad");
    if let Some((exe, db, id, graph)) = discovery {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/discovery-source.py")
            .canonicalize()
            .unwrap();
        let servers = &mut params["config"]["mcp_servers"];
        servers["swift_source"] = json!({"command":"/usr/bin/python3","args":["-I",path],
            "required":true,"default_tools_approval_mode":"approve",
            "enabled_tools":["grep_swift","read_swift"]});
        if graph {
            servers["swift_graph"] = registration(exe, db, id).unwrap();
        }
        let catalog = cwd.join("catalog.json");
        let mut model: Value = serde_json::from_slice(&fs::read(&catalog).unwrap()).unwrap();
        model["models"][0]["base_instructions"] =
            json!("Inspect the selected Wikipedia iOS revision using the available tools.");
        fs::write(catalog, model.to_string()).unwrap();
    }
    let reply = client
        .request("thread/start", params.clone(), LIMIT)
        .await
        .unwrap();
    policy::confirm(&reply, &params).unwrap();
    let thread = reply["thread"]["id"].as_str().unwrap().to_owned();
    let inventory = client
        .request("mcpServerStatus/list", json!({"threadId":thread}), LIMIT)
        .await
        .unwrap();
    assert!(inventory["nextCursor"].is_null());
    let mut remaining = inventory.clone();
    if let Some((_, _, _, graph)) = discovery {
        let servers = remaining["data"].as_array_mut().unwrap();
        let index = servers
            .iter()
            .position(|v| v["name"] == "swift_source")
            .unwrap();
        let source = servers.remove(index);
        assert_eq!(source["runtimeStatus"], "connected");
        assert_eq!(source["serverInfo"]["name"], "swift-source");
        assert_eq!(source["resources"], json!([]));
        assert_eq!(source["resourceTemplates"], json!([]));
        let tools = source["tools"].as_object().unwrap();
        assert!(
            tools.len() == 2
                && tools.contains_key("grep_swift")
                && tools.contains_key("read_swift")
        );
        if graph {
            policy::inventory(&remaining, "swift_graph").unwrap();
        }
    }
    if !matches!(discovery, Some((_, _, _, true))) {
        for server in remaining["data"].as_array().unwrap() {
            assert_eq!(server["runtimeStatus"], "disabled");
            assert_eq!(server["tools"], json!({}));
        }
    }
    let turn = client
        .request(
            "turn/start",
            json!({"threadId":thread,"environments":[],
        "input":[{"type":"text","text":prompt}]}),
            LIMIT,
        )
        .await
        .unwrap();
    (thread, turn["turn"]["id"].as_str().unwrap().to_owned())
}

fn files(root: &Path, case: &str) -> String {
    let mut paths = vec!["Wikipedia/Code/SearchViewController.swift"];
    if case == "S1" {
        paths.extend([
            "Wikipedia/Code/SearchResultsViewController+ResultsList.swift",
            "Wikipedia/Code/LinkCoordinator.swift",
            "Wikipedia/Code/ArticleCoordinator.swift",
        ]);
    } else {
        paths.extend(
            include_str!("../../../../../docs/reference/clear-history.md")
                .lines()
                .filter(|s| s.starts_with("- ") && !s.starts_with("- P "))
                .map(|s| s.split_once(" = ").unwrap().1),
        );
    }
    let mut context = String::new();
    for path in paths {
        context.push_str(&format!("\n{path}\n"));
        for (i, line) in fs::read_to_string(root.join(path))
            .unwrap()
            .lines()
            .enumerate()
        {
            context.push_str(&format!("{} {line}\n", i + 1));
        }
    }
    context
}

#[tokio::test]
#[ignore = "live Wikipedia comparison via ChatGPT, see reports/tasks/9.2.md"]
async fn wikipedia_comparison() {
    let run = PathBuf::from(std::env::var_os("SG_RUN").unwrap())
        .canonicalize()
        .unwrap();
    let root = run.parent().unwrap().join("wikipedia-source");
    let case = std::env::var("SG_CASE").unwrap();
    assert!(matches!(case.as_str(), "S1" | "S2"));
    let mode = std::env::var("SG_MODE").unwrap();
    let discovery = matches!(mode.as_str(), "repo" | "assisted");
    let protocol = if discovery {
        include_str!("../../../../../docs/reference/discovery.md")
    } else {
        include_str!("../../../../../docs/reference/comparison.md")
    };
    let question = protocol
        .lines()
        .find_map(|s| s.strip_prefix(&format!("{case} | ")))
        .unwrap();
    let mut prompt=format!("{question} Ответь по-русски до 250 слов. Дай ссылки файл:строка. Отделяй предположения от доказанных фактов. ");
    let cwd = tempfile::tempdir().unwrap();
    let db = cwd.path().join("graph.sqlite");
    let graph = read_json_lines(BufReader::new(
        fs::File::open(run.join("wikipedia.jsonl")).unwrap(),
    ))
    .unwrap();
    let id = Store::open(&db).unwrap().save(&root, &graph).unwrap();
    let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/swift-graph-mcp");
    let description = run.join(format!("{case}-description.txt"));
    match mode.as_str(){
        "repo" | "assisted" => prompt.push_str("Самостоятельно найди код в Wikipedia iOS. Если доступен Swift Graph, начни с его поиска и изучи связи, проверяй пробелы по исходникам. Иначе используй поиск и чтение Swift. До 12 обращений к инструментам."),
        "description"=>{
            let start=if case=="S1"{"openArticle в SearchResultsViewController"}else{"deleteAll в SearchViewController"};
            prompt=format!("Кратко опиши сценарий {start} через граф Swift Graph, до 100 слов по-русски, до 6 обращений к инструментам. Не выдумывай переходы.");
        }
        "graph"=>prompt.push_str(&format!("Используй граф Swift Graph, до 12 обращений к инструментам. Предварительное описание для проверки:\n{}",fs::read_to_string(description).unwrap())),
        "broad"=>prompt.push_str(&format!("Используй только следующие полные файлы с номерами строк.{}",files(&root,&case))),
        _=>panic!("unknown mode")
    }
    let server = Server::default();
    let client = server.connect().await.unwrap();
    assert_eq!(login::account(&client).await.unwrap(), Account::ChatGpt);
    let mut events = client.subscribe().unwrap();
    let mut session = GraphSession::default();
    let (thread, turn) = if mode == "broad" || discovery {
        isolated(
            &client,
            &prompt,
            cwd.path(),
            discovery.then_some((&exe, &db, id, mode == "assisted")),
        )
        .await
    } else {
        let thread = session
            .select(&client, &exe, &db, id)
            .await
            .unwrap()
            .to_owned();
        let turn = session.start_turn(&thread, &prompt).await.unwrap();
        (thread, turn)
    };
    println!("{case} {mode} {thread} {turn}");
    let mut answer = String::new();
    let mut usage = Value::Null;
    let mut calls = 0;
    let status = tokio::time::timeout(Duration::from_secs(300), async {
        loop {
            let msg = events.recv().await.unwrap();
            let p = &msg["params"];
            if p["threadId"] != thread {
                continue;
            }
            match msg["method"].as_str() {
                Some("thread/tokenUsage/updated") => {
                    usage = p["tokenUsage"]["total"].clone();
                    println!("usage {usage}");
                }
                Some("item/completed") if p["turnId"] == turn => {
                    let item = &p["item"];
                    match item["type"].as_str().unwrap() {
                        "agentMessage" => answer = item["text"].as_str().unwrap().to_owned(),
                        "mcpToolCall" => {
                            assert_ne!(mode, "broad");
                            calls += 1;
                            println!(
                                "{} {} {} {}",
                                item["server"], item["tool"], item["status"], item["arguments"]
                            );
                        }
                        "reasoning" | "userMessage" => {}
                        other => panic!("unexpected {other}"),
                    }
                }
                Some("turn/completed") if p["turn"]["id"] == turn => break p["turn"].clone(),
                _ => {}
            }
        }
    })
    .await;
    session.close().await.unwrap();
    server.shutdown().await.unwrap();
    let status = status.unwrap();
    assert_eq!(status["status"], "completed", "{}", status["error"]);
    assert!(
        !answer.is_empty() && usage["inputTokens"].is_number() && usage["outputTokens"].is_number()
    );
    assert!(mode == "broad" || calls > 0);
    fs::write(run.join(format!("{case}-{mode}.txt")), &answer).unwrap();
    println!("{answer}");
}
