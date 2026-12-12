//
//  async_boundaries.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use std::{
    collections::HashMap,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};
use swift_graph::{
    direct::{build, Input},
    graph::*,
    store::{Direction, Store},
};

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn control_flow_async_and_completion_paths_match_the_sdk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ControlFlow");
    let dir = PathBuf::from(std::env::var("EVENT_FACTS").unwrap());
    let sdk = PathBuf::from(std::env::var("SIMULATOR_SDK").unwrap());
    let version = std::env::var("SIMULATOR_VERSION").unwrap();
    let inputs = ["AppDelegate", "ExamplesViewController", "Scenarios"].map(|file| Input {
        target: "ControlFlow".into(),
        module: "ControlFlow".into(),
        facts: BufReader::new(fs::File::open(dir.join(format!("{file}.swift.jsonl"))).unwrap()),
    });
    let graph = build(&root, inputs).unwrap();
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let mut nodes = HashMap::new();
    for row in graph.records() {
        let Record::Node { id, .. } = &row.payload else {
            continue;
        };
        let Record::Node {
            name,
            declaration,
            kind,
            api,
            ..
        } = store.node(snapshot, id).unwrap().unwrap().payload
        else {
            panic!()
        };
        let key = if matches!(kind, NodeKind::ExternalOperation) {
            let api = api.unwrap();
            assert!(!api.summary.is_empty());
            assert_eq!(api.sdk, format!("iPhoneSimulator{version}"));
            let source = fs::read_to_string(sdk.join(&api.path)).unwrap();
            let signature = source.lines().nth(api.line as usize - 1).unwrap();
            match name.as_str() {
                "Task.init(name:priority:operation:)" => {
                    assert!(
                        signature.contains("init(name:")
                            && signature.contains("operation:")
                            && signature.contains("() async -> Success")
                    );
                    "task".into()
                }
                "Task.yield()" => {
                    assert!(signature.contains("static func yield() async"));
                    "yield".into()
                }
                "UIView.animate(withDuration:animations:completion:)" => {
                    assert!(
                        signature.contains("animateWithDuration:")
                            && signature.contains("NS_NOESCAPE")
                            && signature.contains("__nullable)(BOOL finished)")
                            && !signature.contains("delay:")
                    );
                    "animate".into()
                }
                _ => name,
            }
        } else if let Some(loc) = declaration {
            let text = fs::read_to_string(root.join(&loc.file)).unwrap();
            let line = text[..loc.start_byte as usize].matches('\n').count() + 1;
            let file = if loc.file.ends_with("Scenarios.swift") {
                "S"
            } else {
                "V"
            };
            format!("{file}{line}")
        } else {
            name
        };
        nodes.insert(id, key);
    }
    let mut edges = Vec::new();
    for (id, source) in &nodes {
        for edge in store.edges(snapshot, id, Direction::Outgoing).unwrap() {
            let Record::Execution {
                kind,
                target,
                certainty,
                external_implementation,
                evidence,
                ..
            } = edge.record.payload
            else {
                continue;
            };
            let (line, _) = store.call_line(snapshot, edge.id).unwrap();
            let Target::Resolved { node } = target else {
                assert!(!matches!(
                    source.as_str(),
                    "S101" | "S102" | "S104" | "V129" | "S90"
                ));
                continue;
            };
            let dest = &nodes[&node];
            if !matches!(
                source.as_str(),
                "S101" | "S102" | "S104" | "V129" | "S90" | "animate" | "task" | "yield"
            ) && !matches!(
                dest.as_str(),
                "S96" | "S109" | "V129" | "S102" | "S104" | "task" | "animate" | "yield"
            ) {
                continue;
            }
            let expression = store.call_source(snapshot, edge.id).unwrap();
            let param = evidence
                .iter()
                .find_map(|e| e.detail.strip_prefix("Аргумент "))
                .unwrap_or("-");
            if external_implementation {
                assert!(evidence
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::ApiContract)));
            }
            if param != "-" {
                assert!(expression.starts_with('{'));
            }
            for e in &evidence {
                if matches!(e.kind, EvidenceKind::Await | EvidenceKind::AfterAwait) {
                    let text = fs::read_to_string(root.join(&e.location.file)).unwrap();
                    let awaited =
                        &text[e.location.start_byte as usize..e.location.end_byte as usize];
                    assert_eq!(
                        awaited,
                        if line == 130 {
                            "await flow.asynchronous(trace: trace)"
                        } else {
                            "await Task.yield()"
                        }
                    );
                }
            }
            let boundary = if evidence
                .iter()
                .any(|e| matches!(e.kind, EvidenceKind::Await))
            {
                "await"
            } else if evidence
                .iter()
                .any(|e| matches!(e.kind, EvidenceKind::AfterAwait))
            {
                "after"
            } else {
                "-"
            };
            edges.push(format!("{source} {line} {kind:?} {dest} {certainty:?} {external_implementation} {param} {boundary}"));
        }
    }
    edges.sort();
    println!("{edges:#?}");
    assert_eq!(
        edges,
        [
            "S101 102 Call animate Established true - -",
            "S101 102 RegisterCallback S102 Established true animations -",
            "S101 104 RegisterCallback S104 Established true completion -",
            "S104 105 Call S109 Established false - -",
            "S90 91 Call S11 Established false - -",
            "S90 92 Call yield Established true - await",
            "S90 93 Call S96 Established false - after",
            "V117 129 Call task Established true - -",
            "V117 129 RegisterCallback V129 Established true operation -",
            "V129 130 Call S90 Established false - await",
            "animate 102 InvokeCallback S102 Possible true animations -",
            "animate 104 InvokeCallback S104 Possible true completion -",
            "task 129 AsyncStart V129 Possible true operation -",
        ]
    );
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn repeated_api_calls_do_not_share_callbacks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let file = PathBuf::from(std::env::var("EVENT_FACTS").unwrap()).join("callbacks.jsonl");
    let input = Input {
        target: "CallbackSites".into(),
        module: "CallbackSites".into(),
        facts: BufReader::new(fs::File::open(file).unwrap()),
    };
    let graph = build(&root, [input]).unwrap();
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let mut paths = Vec::new();
    for row in graph.records() {
        let Record::Node {
            id,
            kind: NodeKind::ExternalOperation,
            ..
        } = &row.payload
        else {
            continue;
        };
        let incoming = store.edges(snapshot, id, Direction::Incoming).unwrap();
        assert_eq!(incoming.len(), 1);
        let (site, _) = store.call_line(snapshot, incoming[0].id).unwrap();
        for edge in store.edges(snapshot, id, Direction::Outgoing).unwrap() {
            let Record::Execution {
                kind: TransitionKind::InvokeCallback,
                certainty: Certainty::Possible,
                external_implementation: true,
                evidence,
                ..
            } = edge.record.payload
            else {
                panic!("unexpected callback")
            };
            let binding = evidence
                .iter()
                .find(|e| matches!(e.kind, EvidenceKind::CallbackArgument))
                .unwrap();
            paths.push((
                site,
                store.call_line(snapshot, edge.id).unwrap().0,
                binding.detail.clone(),
            ));
        }
    }
    paths.sort();
    println!("{paths:?}");
    assert_eq!(
        paths,
        [
            (12, 12, "Аргумент animations".into()),
            (13, 13, "Аргумент animations".into()),
            (13, 15, "Аргумент completion".into())
        ]
    );
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn optional_callback_matches_property_usr_and_receiver_not_just_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let file = PathBuf::from(std::env::var("EVENT_FACTS").unwrap()).join("callbacks.jsonl");
    let graph = build(
        &root,
        [Input {
            target: "CallbackSites".into(),
            module: "CallbackSites".into(),
            facts: BufReader::new(fs::File::open(file).unwrap()),
        }],
    )
    .unwrap();
    let text = fs::read_to_string(root.join("CallbackSites.swift")).unwrap();
    let line = |loc: &Location| text[..loc.start_byte as usize].matches('\n').count() + 1;
    let traversal = swift_graph::scenario::Traversal::new(&graph);
    let declarations: HashMap<_, _> = graph
        .records()
        .iter()
        .filter_map(|row| match &row.payload {
            Record::Node {
                id,
                declaration: Some(loc),
                ..
            } => Some((id, line(loc))),
            _ => None,
        })
        .collect();
    let entry = *declarations.iter().find(|(_, l)| **l == 25).unwrap().0;
    let scenario = traversal.from_node(entry).unwrap();
    let contexts: HashMap<_, _> = traversal.by_receiver(entry).collect();
    assert_eq!(contexts.len(), 2);
    let mut actual = Vec::new();
    for edge in scenario.edges {
        let Record::Execution {
            source,
            target: Target::Resolved { node },
            kind: TransitionKind::InvokeCallback,
            certainty: Certainty::Possible,
            external_implementation: false,
            location,
            evidence,
        } = edge
        else {
            continue;
        };
        assert_eq!(source, entry);
        assert!(evidence
            .iter()
            .any(|e| matches!(e.kind, EvidenceKind::IfFalse) && e.detail == "semantic"));
        let receiver = &evidence
            .iter()
            .find(|e| matches!(e.kind, EvidenceKind::ReceiverBinding))
            .unwrap()
            .location;
        actual.push((line(location), line(receiver), declarations[node]));
        let scoped = &contexts[receiver];
        assert_eq!(
            scoped
                .edges
                .iter()
                .filter(|e| matches!(e,Record::Execution{source,..} if source==entry))
                .count(),
            1
        );
        assert!(scoped.nodes.contains(&node));
    }
    actual.sort();
    assert_eq!(actual, [(29, 39, 42), (29, 40, 43)]);
}
