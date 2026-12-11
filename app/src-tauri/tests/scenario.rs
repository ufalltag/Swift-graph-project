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
    assert!(matches!(scenario.edges[3], Record::Execution {
        source, target: Target::Resolved { node }, ..
    } if source == scenario.nodes[1] && node == scenario.entry));
}
