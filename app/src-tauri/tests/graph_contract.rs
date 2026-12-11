//
//  graph_contract.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use swift_graph::graph::{read_json_lines, Certainty, Record, Target};
const SAMPLE: &str = include_str!("../../../fixtures/graph/example.jsonl");

#[test]
fn reads_structural_and_all_execution_states() {
    let graph = read_json_lines(SAMPLE.as_bytes()).unwrap();
    assert_eq!(graph.records().len(), 7);
    assert!(matches!(
        graph.records()[3].payload,
        Record::Structural { .. }
    ));
    assert!(matches!(
        graph.records()[4].payload,
        Record::Execution {
            certainty: Certainty::Established,
            external_implementation: false,
            ..
        }
    ));
    assert!(matches!(
        graph.records()[5].payload,
        Record::Execution {
            certainty: Certainty::Possible,
            external_implementation: true,
            ..
        }
    ));
    assert!(matches!(
        graph.records()[6].payload,
        Record::Execution {
            target: Target::Unresolved { .. },
            certainty: Certainty::Unresolved,
            ..
        }
    ));
}

#[test]
fn rejects_invalid_contracts_with_line_number() {
    let lines: Vec<serde_json::Value> = SAMPLE
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    for (row, field, value) in [
        (4, "evidence", serde_json::json!([])),
        (4, "certainty", serde_json::json!("unresolved")),
        (
            4,
            "target",
            serde_json::json!({"kind":"resolved","node":"missing"}),
        ),
        (
            4,
            "location",
            serde_json::json!({"file":"a","revision":"v1","start_byte":9,"end_byte":2}),
        ),
        (6, "certainty", serde_json::json!("established")),
        (1, "id", serde_json::json!("type")),
    ] {
        let mut changed = lines.clone();
        changed[row]["payload"][field] = value;
        let input = changed
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            read_json_lines(input.as_bytes()).unwrap_err().line,
            row + 1,
            "{field}"
        );
    }
}

#[test]
fn rejects_missing_required_fields_version_and_malformed_json() {
    for input in [
        SAMPLE.replace("\"version\": 1", "\"version\": 2"),
        SAMPLE.replace(", \"external_implementation\": false", ""),
        String::new(),
        "{broken}".into(),
    ] {
        assert!(read_json_lines(input.as_bytes()).is_err());
    }
}

#[test]
fn supports_forward_references_and_roundtrip() {
    let input = SAMPLE.lines().rev().collect::<Vec<_>>().join("\n");
    let graph = read_json_lines(input.as_bytes()).unwrap();
    let serialized = graph
        .records()
        .iter()
        .map(|r| serde_json::to_string(r).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        read_json_lines(serialized.as_bytes())
            .unwrap()
            .records()
            .len(),
        7
    );
}

#[test]
fn api_description_requires_external_node_and_sdk_relative_location() {
    use serde_json::json;
    let mut row = json!({"version":1,"payload":{
        "record":"node","id":"a","identity":"external:a","module":"Client",
        "name":"Operation","kind":"external_operation",
        "api":{"summary":"Sample operation","path":"Headers/Test.h","line":2,"sdk":"SampleSDK"}
    }});
    let valid = |value: &serde_json::Value| read_json_lines(value.to_string().as_bytes()).is_ok();
    assert!(valid(&row));
    for (field, invalid) in [
        ("path", json!("../Test.h")),
        ("path", json!("/Test.h")),
        ("line", json!(0)),
        ("summary", json!(" ")),
        ("sdk", json!("")),
    ] {
        let mut bad = row.clone();
        bad["payload"]["api"][field] = invalid;
        assert!(!valid(&bad));
    }
    row["payload"]["kind"] = json!("method");
    assert!(!valid(&row));
}
