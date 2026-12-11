//
//  dispatch.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use std::{collections::HashMap, fs, io::BufReader, path::Path};
use swift_graph::{
    direct::{build, Input},
    graph::*,
    store::{Direction, Store},
};

#[test]
#[ignore = "run sh scripts/check-dispatch.sh with a rebuilt Swift CLI"]
fn control_flow_matches_p1_p2_and_override_after_storage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ControlFlow");
    let text = fs::read_to_string(root.join("Sources/Scenarios.swift")).unwrap();
    let line = |loc: &Location| {
        assert_eq!(loc.file, "Sources/Scenarios.swift");
        text[..loc.start_byte as usize].matches('\n').count() + 1
    };
    let facts = fs::File::open(std::env::var("DISPATCH_FACTS").unwrap()).unwrap();
    let graph = build(
        &root,
        [Input {
            target: "ControlFlow".into(),
            module: "ControlFlow".into(),
            facts: BufReader::new(facts),
        }],
    )
    .unwrap();
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let mut methods = HashMap::new();
    for row in graph.records() {
        if let Record::Node {
            id,
            kind: NodeKind::Method,
            declaration: Some(loc),
            ..
        } = &row.payload
        {
            methods.insert(id, line(loc));
        }
    }
    let mut actual = Vec::new();
    let mut overrides = Vec::new();
    for (id, source) in &methods {
        for edge in store.edges(snapshot, id, Direction::Outgoing).unwrap() {
            match edge.record.payload {
                Record::Structural {
                    target,
                    kind: StructuralKind::Overrides,
                    ..
                } => overrides.push((*source, methods[&target])),
                Record::Execution {
                    target,
                    kind: TransitionKind::Call,
                    certainty,
                    evidence,
                    external_implementation,
                    ..
                } => {
                    let (site, source_line) = store.call_line(snapshot, edge.id).unwrap();
                    if matches!(*source, 28 | 32 | 59) {
                        if let Target::Resolved { node } = &target {
                            assert!(!matches!(methods[node], 28 | 32 | 55 | 59));
                        }
                    }
                    if !matches!(site, 39 | 49 | 66) {
                        continue;
                    }
                    assert!(!external_implementation);
                    let Target::Resolved { node } = target else {
                        panic!("unresolved at {site}")
                    };
                    let dest = methods[&node];
                    let expression = store.call_source(snapshot, edge.id).unwrap();
                    assert!(source_line.contains(&expression));
                    assert_eq!(
                        expression,
                        if site == 66 {
                            "presenter.present(trace: trace)"
                        } else {
                            "opener.open(trace: trace)"
                        }
                    );
                    let bindings: Vec<_> = evidence
                        .iter()
                        .filter(|e| matches!(e.kind, EvidenceKind::ReceiverBinding))
                        .collect();
                    assert_eq!(bindings.len(), 1);
                    let binding = bindings[0];
                    let span = &text
                        [binding.location.start_byte as usize..binding.location.end_byte as usize];
                    assert!(binding.detail.contains(span));
                    if site == 49 {
                        assert!(binding
                            .detail
                            .contains(&format!("if useRemote ({})", dest == 32)));
                    }
                    assert!(span.contains(match dest {
                        28 => "LocalOpener()",
                        32 => "RemoteOpener()",
                        59 => "DetailPresenter()",
                        _ => panic!("wrong target {dest}"),
                    }));
                    assert!(evidence.iter().any(
                        |e| matches!(e.kind, EvidenceKind::Index) && line(&e.location) == site
                    ));
                    assert!(evidence.iter().any(|e| line(&e.location) == dest
                        && if site == 66 {
                            matches!(e.kind, EvidenceKind::Index)
                        } else {
                            matches!(e.kind, EvidenceKind::ProtocolConformance)
                        }));
                    actual.push(format!(
                        "{source} @ {site} {expression} -> {dest} {certainty:?} via {}",
                        line(&binding.location)
                    ));
                }
                _ => {}
            }
        }
    }
    actual.sort();
    println!("{actual:#?}\noverrides {overrides:?}");
    assert_eq!(
        actual,
        [
            "37 @ 39 opener.open(trace: trace) -> 28 Established via 38",
            "42 @ 49 opener.open(trace: trace) -> 28 Possible via 47",
            "42 @ 49 opener.open(trace: trace) -> 32 Possible via 45",
            "64 @ 66 presenter.present(trace: trace) -> 59 Established via 65",
        ]
    );
    assert_eq!(overrides, [(59, 55)]);
}
