//
//  change.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use serde_json::{json, Value};
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};
use swift_graph::{graph::read_json_lines, store::Store};

pub fn database(export: &Path) -> PathBuf {
    let graph = read_json_lines(BufReader::new(File::open(export).unwrap())).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ControlFlow");
    let path = std::env::temp_dir().join(format!("chat-{}.sqlite", std::process::id()));
    Store::open(&path).unwrap().save(&root, &graph).unwrap();
    println!("Test database {}", path.display());
    path
}

fn calls(batch: Vec<(&str, Value)>, step: usize) -> Value {
    let tools:Vec<_>=batch.into_iter().enumerate().map(|(i,(name,args))|{
        println!("{name} {args}");
        json!({"id":format!("call_{step}_{i}"),"type":"function","function":{"name":name,"arguments":args.to_string()}})
    }).collect();
    json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":tools}}]})
}

// Return the next tool request only after checking the preceding result.
pub fn respond(payload: Value) -> Value {
    assert_eq!(payload["model"], "gpt-5-mini");
    assert_eq!(payload["store"], false);
    assert_eq!(payload["tools"].as_array().unwrap().len(), 5);
    let messages = payload["messages"].as_array().unwrap();
    let results: Vec<Value> = messages
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect();
    let step = results.len();
    match step {
        0 => calls(vec![("search", json!({"query":"open(trace:)"}))], step),
        1 => {
            let items = results[0]["items"].as_array().unwrap();
            assert_eq!(items.len(), 3);
            calls(
                items
                    .iter()
                    .map(|item| ("get_node", json!({"id":item["id"]})))
                    .collect(),
                step,
            )
        }
        4 => {
            for (result, line) in results[1..].iter().zip([24, 28, 32]) {
                assert_eq!(result["source"]["line"], line);
            }
            calls(
                results[2..]
                    .iter()
                    .map(|r| {
                        (
                            "get_neighbors",
                            json!({"id":r["id"],"direction":"incoming"}),
                        )
                    })
                    .collect(),
                step,
            )
        }
        6 => {
            let edges: Vec<_> = results[4..]
                .iter()
                .flat_map(|r| r["items"].as_array().unwrap())
                .filter(|item| item["edge"]["record"] == "execution")
                .collect();
            assert_eq!(edges.len(), 3);
            calls(
                edges
                    .iter()
                    .map(|edge| ("get_source", json!({"edge_id":edge["edge_id"]})))
                    .collect(),
                step,
            )
        }
        9 => {
            for (result, (line, certainty)) in
                results[6..]
                    .iter()
                    .zip([(39, "established"), (49, "possible"), (49, "possible")])
            {
                assert_eq!(result["source"]["line"], line);
                assert_eq!(result["source"]["certainty"], certainty);
                assert!(result["source"]["code"]
                    .as_str()
                    .unwrap()
                    .contains("opener.open(trace: trace)"));
            }
            let answer = json!({
                "affected":"Измените ArticleOpening.open [1], реализации LocalOpener [2] и RemoteOpener [3], вызовы в fixed [4] и dynamic [5] [6].",
                "dependencies":"Обе реализации должны соответствовать ArticleOpening. Передайте requestID вместе с Trace.",
                "complexity":"Средняя. В этом снимке нужно согласовать три сигнатуры и два места вызова.",
                "risks":"При несовпадении сигнатур нарушится соответствие протоколу. Новый UUID на каждом шаге разорвёт связь логов.",
                "uncertainty":"В fixed установлен LocalOpener [4]. В dynamic возможны обе реализации [5] [6]. Источник requestID надо уточнить.",
                "plan":"1. Уточнить источник ID.\n2. Обновить протокол и обе реализации.\n3. Передать ID в обоих вызовах.\n4. Проверить fixed и оба варианта dynamic.",
                "patch":"-    func open(trace: Trace)\n+    func open(trace: Trace, requestID: String)\n\n-        opener.open(trace: trace)\n+        opener.open(trace: trace, requestID: requestID)",
                "citations":[1,2,3,4,5,6]
            });
            json!({"choices":[{"finish_reason":"stop","message":{"content":answer.to_string()}}]})
        }
        _ => panic!("Unexpected tool sequence"),
    }
}
