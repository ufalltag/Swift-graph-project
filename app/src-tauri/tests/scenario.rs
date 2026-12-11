//
//  scenario.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use swift_graph::{graph::*, scenario::Traversal};

const EXAMPLE: &str = include_str!("../../../fixtures/graph/example.jsonl");

#[test]
fn parallel_and_unresolved_edges_survive_but_structure_and_leaves_stop() {
    let graph = read_json_lines(EXAMPLE.as_bytes()).unwrap();
    let index = Traversal::new(&graph);
    let walk = |id: &str| index.from_node(&NodeId(id.into()));
    let scenario = walk("start").unwrap();
    assert_eq!(scenario.nodes.len(), 2);
    assert_eq!(scenario.edges.len(), 3);
    let path = scenario.main_path();
    assert_eq!(path.len(), 1);
    assert_eq!(path[0].preferred.len(), 1);
    assert_eq!(path[0].alternatives.len(), 2);
    assert!(!path[0].ambiguous());
    for (edge, original) in scenario.edges.iter().zip(&graph.records()[4..]) {
        assert!(std::ptr::eq(*edge, &original.payload));
    }
    for id in ["finish", "type"] {
        let leaf = walk(id).unwrap();
        assert_eq!(leaf.nodes, [leaf.entry]);
        assert!(leaf.edges.is_empty());
    }
    assert!(walk("missing").is_none());
    assert_eq!(index.events().count(), 0);
}

#[test]
fn registration_alone_does_not_execute_a_callback() {
    let input = EXAMPLE.replace("\"kind\": \"call\"", "\"kind\": \"register_callback\"");
    let graph = read_json_lines(input.as_bytes()).unwrap();
    let scenario = Traversal::new(&graph)
        .from_node(&NodeId("start".into()))
        .unwrap();
    assert_eq!(scenario.registrations.len(), 3);
    assert_eq!(scenario.nodes, [scenario.entry]);
    assert!(scenario.edges.is_empty());
}

#[test]
fn recursive_call_keeps_the_back_edge_and_expands_the_caller_once() {
    let back = EXAMPLE
        .lines()
        .nth(4)
        .unwrap()
        .replace("\"source\": \"start\"", "\"source\": \"finish\"")
        .replace("\"node\": \"finish\"", "\"node\": \"start\"");
    let graph = read_json_lines(format!("{EXAMPLE}{back}\n").as_bytes()).unwrap();
    let scenario = Traversal::new(&graph)
        .from_node(&NodeId("start".into()))
        .unwrap();
    assert_eq!(scenario.nodes.len(), 2);
    assert_eq!(scenario.edges.len(), 4);
    assert_eq!(scenario.main_path().len(), 2);
    assert!(matches!(scenario.edges[3], Record::Execution {
        source, target: Target::Resolved { node }, ..
    } if source == scenario.nodes[1] && node == scenario.entry));
}

fn competing_calls(certainty: &str, proof: &str, reverse: bool) -> Graph {
    use serde_json::json;
    let mut rows: Vec<serde_json::Value> = EXAMPLE
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    // Give the unresolved expression its own call site in this variant.
    let unresolved = &mut rows[6]["payload"];
    unresolved["location"]["start_byte"] = json!(30);
    unresolved["location"]["end_byte"] = json!(45);
    unresolved["evidence"][0]["location"] = unresolved["location"].clone();
    let mut other = rows[2].clone();
    for field in ["identity", "id", "name"] {
        other["payload"][field] = json!("other");
    }
    rows.push(other);
    let mut continuation = rows[4].clone();
    continuation["payload"]["source"] = json!("other");
    rows.push(continuation);
    rows[4]["payload"]["certainty"] = json!(certainty);
    rows[4]["payload"]["evidence"][0]["kind"] = json!(proof);
    rows[5]["payload"]["target"]["node"] = json!("other");
    rows[5]["payload"]["external_implementation"] = json!(false);
    rows[5]["payload"]["evidence"][0]["kind"] = json!("protocol_conformance");
    if reverse {
        rows.reverse();
    }
    let input = rows
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    read_json_lines(input.as_bytes()).unwrap()
}

#[test]
fn stronger_evidence_wins_only_at_the_same_call_site_in_either_order() {
    use swift_graph::scenario::Reason;
    for (certainty, proof, reason) in [
        ("established", "index", Reason::Established),
        ("established", "receiver_binding", Reason::ExactReceiver),
        ("possible", "receiver_binding", Reason::PossibleReceiver),
    ] {
        for reverse in [false, true] {
            let graph = competing_calls(certainty, proof, reverse);
            let scenario = Traversal::new(&graph)
                .from_node(&NodeId("start".into()))
                .unwrap();
            let path = scenario.main_path();
            assert_eq!(scenario.edges.len(), 4);
            assert_eq!(
                path.len(),
                2,
                "the weaker target's continuation stays hidden"
            );
            let step = path.iter().find(|s| s.location.start_byte == 20).unwrap();
            assert!(!step.ambiguous());
            assert_eq!(step.preferred.len(), 1);
            assert_eq!(step.preferred[0].reason, reason);
            assert!(
                matches!(step.preferred[0].target, Target::Resolved{node} if node.0 == "finish")
            );
            assert_eq!(step.alternatives.len(), 1);
            assert_eq!(step.alternatives[0].reason, Reason::Conformance);
            assert!(
                matches!(step.alternatives[0].target, Target::Resolved{node} if node.0 == "other")
            );
            assert!(path
                .iter()
                .any(|s| s.preferred[0].reason == Reason::Unresolved));
        }
    }
}

#[test]
fn equally_supported_targets_keep_both_continuations_regardless_of_order() {
    for reverse in [false, true] {
        let graph = competing_calls("possible", "protocol_conformance", reverse);
        let scenario = Traversal::new(&graph)
            .from_node(&NodeId("start".into()))
            .unwrap();
        let path = scenario.main_path();
        let step = path.iter().find(|s| s.ambiguous()).unwrap();
        assert_eq!(step.preferred.len(), 2);
        assert!(step.alternatives.is_empty());
        assert!(path.iter().any(|s| s.source.0 == "other"));
        assert_eq!(path.len(), 3);
    }
}
