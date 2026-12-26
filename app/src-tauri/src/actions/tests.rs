//
//  tests.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-25.
//

use super::*;
use crate::{codex::Server, graph::read_json_lines};
use std::{fs, path::Path};

async fn examples(dir: &Path) -> Vec<Fragment> {
    let run = PathBuf::from(
        std::env::var_os("SG_RUN").expect("SG_RUN must point to the validation directory"),
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut examples = Vec::new();
    for (name, path, entry, edges) in [
        (
            "events",
            "fixtures/ControlFlow",
            "n53",
            vec![
                55, 185, 186, 190, 199, 200, 205, 206, 211, 212, 213, 216, 217, 219,
            ],
        ),
        (
            "wikipedia",
            "DerivedData/wikipedia-source",
            "n1414",
            vec![3248, 3549, 3550, 3551, 3212, 3213, 3214, 2619, 2620],
        ),
    ] {
        let db = dir.join(format!("{name}.sqlite"));
        let data = fs::read(run.join(format!("{name}.jsonl"))).unwrap();
        let digest = match name {
            "events" => "0ec6a0d32708ac9e1e6f9ba802a8609ed445cde903313f26da6f735532a576a3",
            _ => "448f4ba13e6918cf47d2a12219d4d3b82babd9061ec7a33411e9fdeef76d3f67",
        };
        assert_eq!(crate::store::revision(&data), digest);
        let graph = read_json_lines(data.as_slice()).unwrap();
        let snapshot = Store::open(&db)
            .unwrap()
            .save(&root.join(path), &graph)
            .unwrap();
        examples.push(
            Fragment::load(db, snapshot, NodeId(entry.into()), edges)
                .await
                .unwrap(),
        );
    }
    examples
}

#[tokio::test]
#[ignore = "sends ControlFlow and Wikipedia S1 to ChatGPT"]
async fn actions_codex_live() {
    let dir = tempfile::tempdir().unwrap();
    let cases = examples(dir.path()).await;
    let server = Server::default();
    let client = server.connect().await.unwrap();
    let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/swift-graph-mcp");
    let mut results = Vec::new();
    for case in cases {
        let result = case.codex(&client, &exe, |_| {}).await;
        if let Ok(draft) = &result {
            println!("{} {}", case.entry.0, json!(draft));
        } else {
            println!("{} {:?}", case.entry.0, result);
        }
        results.push((case, result));
    }
    server.shutdown().await.unwrap();
    for (case, result) in results {
        compare(&case, result.unwrap().draft());
    }
}

#[tokio::test]
#[ignore = "sends ControlFlow and Wikipedia S1 to the paid OpenAI API"]
async fn actions_direct_live() {
    let agent = Agent::openai();
    assert!(
        agent.connect(None).await.unwrap(),
        "Swift Graph has no saved API key"
    );
    let dir = tempfile::tempdir().unwrap();
    for case in examples(dir.path()).await {
        let draft = case.direct(&agent).await.unwrap();
        compare(&case, draft.draft());
    }
}

fn sample() -> (Fragment, Value) {
    let case = Fragment {
        db: "unused".into(),
        basis: [7, 11]
            .into_iter()
            .map(|id| {
                use crate::graph::{Certainty, Location};
                (
                    id,
                    verification::Edge {
                        source: NodeId(if id == 7 { "n1" } else { "n2" }.into()),
                        target: (id == 7).then(|| NodeId("n2".into())),
                        certainty: if id == 7 {
                            Certainty::Possible
                        } else {
                            Certainty::Unresolved
                        },
                        location: Location {
                            file: "Sample.swift".into(),
                            revision: "v1".into(),
                            start_byte: 0,
                            end_byte: 1,
                        },
                        evidence: vec![],
                        call: id == 11,
                    },
                )
            })
            .collect(),
        snapshot: 1,
        entry: NodeId("n1".into()),
        facts: vec![
            json!({"edge":7,"source":"n1","target":"n2","kind":"event_delivery"}),
            json!({"edge":11,"source":"n2","certainty":"unresolved"}),
        ],
    };
    let answer = json!({"boundary":"Неизвестно, что произойдёт дальше.",
        "steps":[{"id":"n1","title":"Вы выбираете строку"}],
        "transitions":[{"edge":11,"condition":""}],
        "choices":[]});
    (case, answer)
}

#[test]
fn same_output_decodes_from_codex_text_and_api_envelope() {
    let (case, answer) = sample();
    let mut envelope =
        json!({"choices":[{"finish_reason":"stop","message":{"content":answer.to_string()}}]});
    let direct = case.parse_completion(&envelope).unwrap();
    let codex = case.parse(&answer.to_string()).unwrap();
    assert_eq!(json!(direct), json!(codex));
    assert!(direct.transitions[0].to.is_none());
    envelope["choices"][0]["finish_reason"] = json!("length");
    assert!(case.parse_completion(&envelope).is_err());
    envelope["choices"][0]["finish_reason"] = json!("stop");
    envelope["choices"][0]["message"]["refusal"] = json!("refused");
    assert!(case.parse_completion(&envelope).is_err());
}

#[test]
fn rejects_orphan_choice_and_invented_continuation() {
    let (case, mut answer) = sample();
    answer["steps"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"b","title":"Продолжить","nodes":["n2"],"operations":[]}));
    assert!(case.parse(&answer.to_string()).is_err());
    answer["steps"].as_array_mut().unwrap().pop();
    answer["transitions"][0]["to"] = json!("b");
    assert!(case.parse(&answer.to_string()).is_err());
}

#[test]
fn incomplete_repeated_or_unlisted_edges_do_not_form_a_draft() {
    let (case, mut answer) = sample();
    let original = answer["transitions"].clone();
    for edges in [
        json!([]),
        json!([original[0], original[0]]),
        json!([{"edge":42,"condition":""}]),
    ] {
        answer["transitions"] = edges;
        assert!(case.parse(&answer.to_string()).is_err());
    }
    answer["transitions"] = original;
    answer["boundary"] = json!("  ");
    assert!(case.parse(&answer.to_string()).is_err());
}

#[tokio::test]
#[ignore = "requires both local JSONL snapshots from 10.2, no network"]
async fn actions_local_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let cases = examples(dir.path()).await;
    let rejected: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/rejected-action-drafts.json"
    ))
    .unwrap();
    for case in &cases {
        let first = &rejected[&case.entry.0];
        let rejected_draft: Draft = serde_json::from_value(first.clone()).unwrap();
        assert!(case.check_draft(rejected_draft).is_err());
        assert!(case.parse(&first.to_string()).is_err());
        let reference = reference(&case.entry.0);
        let mut choices = reference["choices"].clone();
        let steps = reference["steps"].as_array().unwrap();
        for choice in choices.as_array_mut().unwrap() {
            let at = steps
                .iter()
                .find(|step| step["id"] == choice["at"])
                .unwrap();
            choice["at"] = at["nodes"][0].clone();
        }
        let labels: Vec<_> = steps
            .iter()
            .rev()
            .map(|s| json!({"id":s["nodes"][0],"title":s["title"]}))
            .collect();
        let conditions: Vec<_> = reference["transitions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| json!({"edge":t["edge"],"condition":t["condition"]}))
            .collect();
        let answer=json!({"steps":labels,"transitions":conditions,"choices":choices,"boundary":reference["boundary"]}).to_string();
        let envelope = json!({"choices":[{"finish_reason":"stop","message":{"content":answer}}]});
        compare(
            case,
            case.verify(case.parse_completion(&envelope).unwrap())
                .unwrap()
                .draft(),
        );
        compare(
            case,
            case.verify(case.parse(&answer).unwrap()).unwrap().draft(),
        );
        let request = case.request();
        assert_eq!(request["store"], false);
        assert!(case
            .prompt()
            .starts_with(request["messages"][0]["content"].as_str().unwrap()));
        assert!(case
            .prompt()
            .ends_with(request["messages"][1]["content"].as_str().unwrap()));
        assert!(case
            .prompt()
            .contains(&request["response_format"]["json_schema"]["schema"].to_string()));
        assert!(!case.prompt().contains(dir.path().to_str().unwrap()));
    }
    let cf = &cases[0];
    let wiki = &cases[1];
    let cf_input: Value = serde_json::from_str(&cf.input()).unwrap();
    let wiki_input: Value = serde_json::from_str(&wiki.input()).unwrap();
    assert_eq!(
        cf_input["foldCandidates"],
        json!([55, 185, 199, 200, 216, 217, 219])
    );
    assert_eq!(
        wiki_input["foldCandidates"],
        json!([2619, 3212, 3213, 3550])
    );
    let cf_hints = cf_input["hints"].to_string();
    let wiki_hints = wiki_input["hints"].to_string();
    assert!(cf_hints.contains("журнал") && cf_hints.contains("строк"));
    assert!(!cf_hints.contains("стать"));
    assert!(wiki_hints.contains("результатов поиска"));
    assert!(!wiki_hints.contains("журнал") && !wiki_hints.contains("строк"));
    assert_eq!(wiki_input["unknown"], json!([2620, 3549]));
    for (input, expected_steps, expected_links) in [(&cf_input, 8, 7), (&wiki_input, 4, 5)] {
        let outline = &input["outline"];
        let steps = outline["steps"].as_array().unwrap();
        let transitions = outline["transitions"].as_array().unwrap();
        assert_eq!(steps.len(), expected_steps);
        assert_eq!(transitions.len(), expected_links);
        for link in transitions {
            assert!(steps.iter().any(|s| s["id"] == link["from"]));
            if input["unknown"].as_array().unwrap().contains(&link["edge"]) {
                assert!(link["to"].is_null());
            } else {
                assert!(steps.iter().any(|s| s["id"] == link["to"]));
            }
        }
    }
    let steps = cf_input["outline"]["steps"].as_array().unwrap();
    assert_eq!(
        steps
            .iter()
            .filter(|s| s["nodes"].as_array().unwrap().contains(&json!("n64")))
            .count(),
        5
    );
    assert!(steps
        .iter()
        .any(|s| s["id"] == "n53" && s["operations"] == json!([55, 185])));
    let links = wiki_input["outline"]["transitions"].as_array().unwrap();
    assert!(links
        .iter()
        .any(|t| t["edge"] == 3248 && t["evidence"] == json!([1, 3, 4])));
    let fallback = links.iter().find(|t| t["edge"] == 3248).unwrap();
    assert!(fallback["Начало условия"]
        .as_str()
        .unwrap()
        .contains("не выполнено хотя бы одно"));
    assert!(links
        .iter()
        .filter(|t| t["edge"] != 3248)
        .all(|t| t.get("Начало условия").is_none()));
    let fact = |i: i64| cf.facts.iter().find(|f| f["edge"] == i).unwrap();
    assert_eq!(fact(186)["Номер строки"], 1);
    assert_eq!(fact(190)["Номер строки"], 4);
    assert_eq!(fact(211)["proof"][0]["kind"], "if_true");
    assert_eq!(fact(212)["proof"][0]["kind"], "if_false");
    for id in [205, 206] {
        assert_eq!(fact(id)["certainty"], "possible");
        assert_eq!(fact(id)["proof"][0]["index"], 2);
    }
    let unresolved: Vec<_> = wiki
        .facts
        .iter()
        .filter(|f| f["certainty"] == "unresolved")
        .map(|f| f["edge"].clone())
        .collect();
    assert_eq!(unresolved, vec![json!(2620), json!(3549)]);
    assert!(wiki
        .facts
        .iter()
        .any(|f| f["edge"] == 3248 && f["certainty"] == "possible"));
    for ids in [vec![55, 55], vec![55, 211], vec![55, 3248], vec![1]] {
        assert!(
            Fragment::load(cf.db.clone(), cf.snapshot, cf.entry.clone(), ids)
                .await
                .is_err()
        );
    }
}

// Same structural rubric for both providers. Wording is assessed separately.
fn compare(case: &Fragment, draft: &Draft) {
    let (internal, conditional, unknown): (&[i64], &[i64], &[i64]) = match case.entry.0.as_str() {
        "n53" => (
            &[55, 185, 199, 200, 216, 217, 219],
            &[186, 190, 205, 206, 211, 212],
            &[],
        ),
        "n1414" => (
            &[3550, 3212, 3213, 2619],
            &[3248, 3549, 3551, 3214, 2620],
            &[3549, 2620],
        ),
        _ => panic!("missing reference"),
    };
    let step = |edge| {
        draft
            .steps
            .iter()
            .find(|s| s.operations.contains(&edge))
            .unwrap()
    };
    let transition = |edge| draft.transitions.iter().find(|t| t.edge == edge).unwrap();
    for &edge in internal {
        let s = step(edge);
        let fact = case.facts.iter().find(|f| f["edge"] == edge).unwrap();
        for end in ["source", "target"] {
            assert!(s.nodes.iter().any(|id| fact[end] == id.0), "{edge} {end}");
        }
    }
    for &edge in conditional {
        let t = transition(edge);
        assert!(
            !t.condition.trim().is_empty() && !t.evidence.is_empty(),
            "{edge}"
        );
        assert_eq!(t.to.is_none(), unknown.contains(&edge), "{edge}");
        let expected = match edge {
            205 | 206 => &[2][..],
            3549 | 3551 | 2620 => &[1, 2],
            _ => &[1],
        };
        assert!(expected.iter().all(|i| t.evidence.contains(i)), "{edge}");
        let fact = case.facts.iter().find(|f| f["edge"] == edge).unwrap();
        for index in &t.evidence {
            assert!(
                fact["proof"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["index"] == *index),
                "{edge}"
            );
        }
    }
    for link in &draft.transitions {
        assert!(!link.condition.contains("oneBasedIndex"));
    }
    if case.entry.0 == "n53" {
        assert_eq!(step(55).id, step(185).id);
        assert_eq!(transition(213).from, transition(211).from);
        for (input, alternatives, continuation) in
            [(190, [211, 212], Some(213)), (186, [205, 206], None)]
        {
            let choice = draft
                .choices
                .iter()
                .find(|c| c.input == Some(input))
                .unwrap();
            assert_eq!(choice.continuation, continuation);
            assert_eq!(choice.alternatives.len(), 2);
            for edge in alternatives {
                assert!(choice.alternatives.contains(&edge));
                assert_eq!(transition(edge).from, choice.at);
            }
        }
    } else {
        assert!(draft.steps.iter().all(|s| !s.title.contains("строка 1")));
        assert!(!draft.boundary.contains("записать отметку"));
        let route = draft
            .choices
            .iter()
            .find(|c| c.at == transition(3551).from)
            .expect("custom action choice");
        assert_eq!(route.alternatives.len(), 2);
        for id in [3549, 3551] {
            assert!(route.alternatives.contains(&id));
        }
        for (left, right) in [(3248, 3551), (3551, 3214), (3214, 2620)] {
            assert_eq!(transition(left).to.as_ref(), Some(&transition(right).from));
        }
    }
}

// Handwritten references exercise the adapters, never model quality.
fn reference(entry: &str) -> Value {
    if entry == "n1414" {
        return serde_json::from_str(include_str!(
            "../../../../docs/reference/wikipedia-action-draft.json"
        ))
        .unwrap();
    }
    let source: Value = serde_json::from_str(include_str!(
        "../../../../docs/reference/control-flow-actions.json"
    ))
    .unwrap();
    let transitions: Vec<_> = source["transitions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let condition = &t["condition"];
            json!({"edge":t["edge"],"from":t["from"],"to":t["to"],
            "condition":condition["text"].as_str().unwrap_or_default(),
            "evidence":condition["evidence"].as_array().cloned().unwrap_or_default()})
        })
        .collect();
    json!({"steps":source["steps"],"start":source["start"],"choices":source["choices"],
        "transitions":transitions,"boundary":"Неизвестно, появились ли отметки на экране."})
}

#[tokio::test]
#[ignore = "opens a loopback port using only synthetic data"]
async fn actions_direct_loopback() {
    use std::io::{BufRead, BufReader, Read, Write};
    let (case, answer) = sample();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = Agent::new(
        "unused".into(),
        &format!("http://{}", listener.local_addr().unwrap()),
    );
    let expected = case.request();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&socket);
        let mut lines = reader.by_ref().lines().map(Result::unwrap);
        assert_eq!(lines.next().unwrap(), "POST /v1/chat/completions HTTP/1.1");
        let headers: Vec<_> = lines
            .take_while(|line| !line.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect();
        assert!(headers
            .iter()
            .any(|line| line == "authorization: bearer test-only"));
        let size = headers
            .iter()
            .find_map(|s| s.strip_prefix("content-length: "))
            .unwrap()
            .parse()
            .unwrap();
        let mut body = vec![0; size];
        reader.read_exact(&mut body).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), expected);
        let reply =
            json!({"choices":[{"finish_reason":"stop","message":{"content":answer.to_string()}}]})
                .to_string();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",reply.len()).unwrap();
    });
    let draft = case.send(&agent, "test-only").await.unwrap();
    server.join().unwrap();
    assert_eq!(draft.steps[0].title, "Вы выбираете строку");
}

#[test]
fn rejects_model_supplied_snapshot_and_certainty() {
    let (case, answer) = sample();
    for field in ["snapshot", "scope", "status", "certainty"] {
        let mut modified = answer.clone();
        modified[field] = json!("established");
        assert!(case.parse(&modified.to_string()).is_err());
    }
}

fn rejected(case: &Fragment, original: &Value, mutate: impl FnOnce(&mut Value)) {
    let mut invalid = original.clone();
    mutate(&mut invalid);
    assert!(matches!(
        case.recheck(&serde_json::to_vec(&invalid).unwrap()),
        Err(Error::Invalid)
    ));
}

fn link(value: &mut Value, id: i64) -> &mut Value {
    value["draft"]["transitions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["edge"] == id)
        .unwrap()
}

#[tokio::test]
#[ignore = "uses pinned local snapshots from validate-graph.py, no network"]
async fn actions_verified_snapshots() {
    use crate::graph::Certainty::{Established, Possible, Unresolved};
    let dir = tempfile::tempdir().unwrap();
    let cases = examples(dir.path()).await;
    let responses: Value =
        serde_json::from_str(include_str!("../../../../reports/tasks/10.3-codex.json")).unwrap();
    for case in &cases {
        let draft = serde_json::from_value(responses[&case.entry.0].clone()).unwrap();
        let explanation = case.verify(draft).unwrap();
        let bound = json!(explanation);
        let bytes = serde_json::to_vec(&bound).unwrap();
        let restored = case.recheck(&bytes).unwrap();
        compare(case, restored.draft());
        assert_eq!(json!(restored), bound);
        rejected(case, &bound, |v| v["snapshot"] = json!(2));
        rejected(case, &bound, |v| v["scope"] = json!("foreign"));
        rejected(case, &bound, |v| v["entry"] = json!("n0"));
        rejected(case, &bound, |v| v["draft"]["choices"] = json!([]));
        rejected(case, &bound, |v| {
            v["draft"]["steps"][0]["nodes"][0] = json!("n0")
        });
        rejected(case, &bound, |v| {
            v["draft"]["steps"][0]["title"] = json!("Приложение гарантированно откроет статью")
        });
        rejected(case, &bound, |v| {
            v["draft"]["transitions"][0]["edge"] = json!(900000)
        });
        rejected(case, &bound, |v| {
            v["draft"]["choices"][0]["alternatives"][1] = json!(900000)
        });
        rejected(case, &bound, |v| {
            v["draft"]["choices"][0]["input"] = json!(900000)
        });
        rejected(case, &bound, |v| {
            v["draft"]["choices"][0]["continuation"] = json!(900000)
        });

        // A real second snapshot in the same DB, then a different DB with identical local IDs.
        let mut store = Store::open(&case.db).unwrap();
        let graph = store.graph(case.snapshot).unwrap();
        let root = PathBuf::from(&store.snapshots().unwrap()[0].1);
        let second = store.save(&root, &graph).unwrap();
        let ids = case.basis.keys().copied().collect::<Vec<_>>();
        let shifted = ids
            .iter()
            .map(|id| id + graph.records().len() as i64)
            .collect();
        let other = Fragment::load(case.db.clone(), second, case.entry.clone(), shifted)
            .await
            .unwrap();
        assert!(other.recheck(&bytes).is_err());
        let copy = case.db.with_extension("other.sqlite");
        let same_id = Store::open(&copy).unwrap().save(&root, &graph).unwrap();
        assert_eq!(same_id, case.snapshot);
        let other = Fragment::load(copy, same_id, case.entry.clone(), ids)
            .await
            .unwrap();
        assert!(other.recheck(&bytes).is_err());

        if case.entry.0 == "n53" {
            rejected(case, &bound, |v| {
                link(v, 190)["condition"] = json!("Выбрана первая строка")
            });
            for id in [205, 206] {
                assert_eq!(restored.certainty(id), Some((Possible, Possible)));
            }
            for id in [211, 212, 213] {
                assert_eq!(restored.certainty(id), Some((Established, Possible)));
            }
            rejected(case, &bound, |v| {
                v["status"]["205"]["target"] = json!("established")
            });
            rejected(case, &bound, |v| {
                link(v, 205)["condition"] = json!("Переключатель выключен")
            });
            rejected(case, &bound, |v| {
                let first = link(v, 211)["condition"].take();
                link(v, 211)["condition"] = link(v, 212)["condition"].take();
                link(v, 212)["condition"] = first;
            });
            rejected(case, &bound, |v| link(v, 211)["condition"] = json!(""));
            rejected(case, &bound, |v| link(v, 211)["evidence"] = json!([2]));
            rejected(case, &bound, |v| link(v, 211)["to"] = json!("n109"));
            for (id, line) in [(205, 49), (206, 49), (211, 71), (212, 73), (213, 75)] {
                assert_eq!(case.call_line(id).unwrap().0, line);
            }
            println!("ControlFlow: B 211/212 + 213, P2 205/206, source lines 49/71/73/75");
        } else {
            rejected(case, &bound, |v| {
                link(v, 3248)["condition"] = json!("Если выполнены все условия")
            });
            assert_eq!(restored.certainty(3248), Some((Possible, Possible)));
            for id in [3551, 3214] {
                assert_eq!(restored.certainty(id), Some((Established, Possible)));
            }
            assert_eq!(restored.certainty(3549), Some((Unresolved, Unresolved)));
            rejected(case, &bound, |v| {
                v["status"]["3214"]["path"] = json!("established")
            });
            rejected(case, &bound, |v| link(v, 3549)["to"] = json!("n1377"));
            rejected(case, &bound, |v| link(v, 3248)["to"] = json!("n797"));
            rejected(case, &bound, |v| {
                link(v, 3248)["condition"] = json!("Статья обязательно откроется")
            });
            // E02 ends at tap. E03/E04 have no resolved target. E05 starts a separate fragment.
            assert!(Fragment::load(
                case.db.clone(),
                1,
                NodeId("n171".into()),
                vec![2061, 2186, 3229, 3248]
            )
            .await
            .is_err());
            let prefix =
                Fragment::load(case.db.clone(), 1, NodeId("n171".into()), vec![2061, 2186])
                    .await
                    .unwrap();
            let mut invented = sample().1;
            invented["steps"] =
                json!([{"id":"n171","title":"Выбор"},{"id":"n295","title":"Запрос"}]);
            invented["transitions"] = json!([{"edge":2061,"condition":""},{"edge":2186,"condition":"Если найден индекс результата"}]);
            let valid = prefix.parse(&invented.to_string()).unwrap();
            let verified = prefix.verify(valid).unwrap();
            assert_eq!(verified.certainty(2186), Some((Unresolved, Unresolved)));
            rejected(&prefix, &json!(verified), |v| {
                link(v, 2186)["to"] = json!("n1414")
            });
            assert_eq!(prefix.call_line(2186).unwrap().0, 441);
            assert!(case.call_line(2186).is_err());
            for (id, line) in [(3248, 106), (3551, 164), (3214, 58)] {
                assert_eq!(case.call_line(id).unwrap().0, line);
            }
            println!(
                "Wikipedia: rejected E03 → E05, E05–E07 possible, source lines 441/106/164/58"
            );
        }
    }
}

#[test]
fn rechecks_snapshot_operations_and_unresolved_endpoint() {
    let (case, answer) = sample();
    let valid = case
        .verify(case.parse(&answer.to_string()).unwrap())
        .unwrap();
    let bound = json!(valid);
    assert!(case.recheck(&serde_json::to_vec(&bound).unwrap()).is_ok());
    rejected(&case, &bound, |v| v["snapshot"] = json!(2));
    rejected(&case, &bound, |v| {
        v["status"]["7"]["target"] = json!("established")
    });
    rejected(&case, &bound, |v| {
        v["draft"]["steps"][0]["operations"] = json!([11])
    });
    rejected(&case, &bound, |v| link(v, 11)["to"] = json!("n1"));
    rejected(&case, &bound, |v| {
        v["draft"]["boundary"] = json!("Это произойдёт всегда.")
    });
}

#[tokio::test]
#[ignore = "requires SG_RUN with pinned ControlFlow and Wikipedia facts"]
async fn actions_sqlite_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let dir = std::env::var_os("SG_ACTIONS_DEMO")
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned());
    assert!(!dir.join("events.sqlite").exists() && !dir.join("wikipedia.sqlite").exists());
    let responses: Value =
        serde_json::from_str(include_str!("../../../../reports/tasks/10.3-codex.json")).unwrap();
    for case in examples(&dir).await {
        let db = &case.db;
        let entry = case.entry();
        let other = {
            let mut store = Store::open(db).unwrap();
            let graph = store.graph(case.snapshot).unwrap();
            let root = PathBuf::from(&store.snapshots().unwrap()[0].1);
            store.save(&root, &graph).unwrap()
        };
        rusqlite::Connection::open(db)
            .unwrap()
            .execute("DROP TABLE explanations", [])
            .unwrap();
        assert!(Explanation::restore(db, case.snapshot, entry)
            .unwrap()
            .is_none());
        assert!(case.call_line(*case.basis.keys().next().unwrap()).is_ok());
        let draft = serde_json::from_value(responses[&entry.0].clone()).unwrap();
        case.verify(draft).unwrap().save(db).unwrap();
        let restored = Explanation::restore(db, case.snapshot, entry)
            .unwrap()
            .unwrap();
        compare(&case, restored.draft());
        assert!(Explanation::restore(db, other, entry).unwrap().is_none());
        let sql = rusqlite::Connection::open(db).unwrap();
        sql.execute(
            "INSERT INTO explanations SELECT ?1,entry,body FROM explanations WHERE snapshot=?2",
            [other, case.snapshot],
        )
        .unwrap();
        assert!(Explanation::restore(db, other, entry).is_err());
        sql.execute("DELETE FROM explanations WHERE snapshot=?1", [other])
            .unwrap();
        println!(
            "{}: {} actions, snapshot {} empty",
            entry.0,
            restored.draft().steps.len(),
            other
        );
    }
}
