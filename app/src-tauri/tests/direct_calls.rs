//
//  direct_calls.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
use swift_graph::{
    direct::{build, Input},
    graph::*,
    store::{Direction, Store},
    workspace::import_workspace,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .canonicalize()
        .unwrap()
}

#[test]
fn syntax_alone_keeps_unresolved_call_and_rejects_stale_revision() {
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let root = root();
    let file = root.join("DirectCalls.swift");
    let text = fs::read_to_string(&file).unwrap();
    let start = text.find("screen.render()").unwrap();
    let revision: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut row = json!({
        "version": 1,
        "payload": {
            "file": file, "revision": revision, "record": "syntax",
            "kind": "functionCallExpr", "name": "render", "anchor_byte": start+7,
            "start_byte": start, "end_byte": start+"screen.render()".len()
        }
    });
    let analyze = |data: &str| {
        build(
            &root,
            [Input {
                target: "Sample".into(),
                module: "Sample".into(),
                facts: data.as_bytes(),
            }],
        )
    };
    let graph = analyze(&row.to_string()).unwrap();
    assert!(
        matches!(&graph.records()[1].payload,Record::Execution{certainty:Certainty::Unresolved,target:Target::Unresolved{reference,..},..} if reference=="screen.render()")
    );
    row["payload"]["revision"] = json!("stale");
    assert!(analyze(&row.to_string()).is_err());
}

#[test]
#[ignore = "run sh scripts/check-direct-calls.sh with a rebuilt Swift CLI"]
fn indexed_declarations_and_calls_survive_storage() {
    let root = root();
    let dir = PathBuf::from(std::env::var("DIRECT_FACTS").unwrap());
    let workspace = import_workspace(&root.join("WorkspaceModules/Modules.xcworkspace")).unwrap();
    let inputs = ["ClientModule", "Direct", "Overloads", "ServiceModule"].map(|module| {
        let target = if let Some(project) = module.strip_suffix("Module") {
            let owners =
                workspace.owners(&root.join(format!("WorkspaceModules/{project}/Code.swift")));
            assert_eq!(owners.len(), 1);
            serde_json::to_string(&owners[0]).unwrap()
        } else {
            module.to_owned()
        };
        Input {
            target,
            module: module.into(),
            facts: std::io::BufReader::new(
                fs::File::open(dir.join(format!("{module}.jsonl"))).unwrap(),
            ),
        }
    });
    let graph = build(&root, inputs).unwrap();
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let mut nodes = HashMap::new();
    let line = |loc: &Location| {
        let text = fs::read_to_string(root.join(&loc.file)).unwrap();
        text[..loc.start_byte as usize].matches('\n').count() + 1
    };
    for row in graph.records() {
        if let Record::Node {
            id,
            declaration,
            kind,
            module,
            name,
            ..
        } = &row.payload
        {
            let persisted = store.node(snapshot, id).unwrap().unwrap();
            assert_eq!(
                serde_json::to_value(persisted).unwrap(),
                serde_json::to_value(row).unwrap()
            );
            nodes.insert(
                id,
                (declaration.as_ref().map_or(0, &line), kind, module, name),
            );
        }
    }
    let mut structure = Vec::new();
    let mut direct = Vec::new();
    let mut possible = Vec::new();
    let mut unresolved = Vec::new();
    for (id, (src, kind, module, name)) in &nodes {
        for edge in store.edges(snapshot, id, Direction::Outgoing).unwrap() {
            match edge.record.payload {
                Record::Structural {
                    target,
                    kind: relation,
                    ..
                } if module.as_str() == "Direct" => {
                    let (dst, to, ..) = nodes[&target];
                    structure.push(format!("{kind:?}@{src} {relation:?} {to:?}@{dst}"));
                }
                Record::Execution {
                    target: Target::Resolved { node },
                    certainty: Certainty::Established,
                    location,
                    evidence,
                    ..
                } => {
                    let (dst, _, dest_module, dest_name) = nodes[&node];
                    assert!(evidence
                        .iter()
                        .any(|e| matches!(e.kind, EvidenceKind::Index)));
                    let call = store.call_source(snapshot, edge.id).unwrap();
                    let (number, source_line) = store.call_line(snapshot, edge.id).unwrap();
                    assert_eq!(number, line(&location));
                    assert!(source_line.contains(&call));
                    assert_eq!(*module != dest_module, call == "serviceMessage()");
                    direct.push(format!(
                        "{name}@{src} {}:{} {call} -> {dest_name}@{dst}",
                        location.file,
                        line(&location)
                    ));
                }
                Record::Execution {
                    target: Target::Resolved { node },
                    certainty: Certainty::Possible,
                    evidence,
                    ..
                } => {
                    assert!(evidence
                        .iter()
                        .any(|e| matches!(e.kind, EvidenceKind::ProtocolConformance)));
                    assert!(!evidence
                        .iter()
                        .any(|e| matches!(e.kind, EvidenceKind::ReceiverBinding)));
                    possible.push((
                        *src,
                        store.call_source(snapshot, edge.id).unwrap(),
                        nodes[&node].0,
                    ));
                }
                Record::Execution {
                    target: Target::Unresolved { reference, .. },
                    ..
                } => unresolved.push(reference),
                Record::Execution { .. } => panic!("unexpected certainty"),
                _ => {}
            }
        }
    }
    structure.sort();
    direct.sort();
    unresolved.sort();
    println!("{structure:#?}\n{direct:#?}\n{unresolved:#?}");
    assert_eq!(
        structure,
        [
            "Extension@16 ConformsTo Protocol@8",
            "Extension@16 Declares Method@17",
            "Extension@16 Extends Type@12",
            "File@0 Declares Extension@16",
            "File@0 Declares Method@20",
            "File@0 Declares Method@21",
            "File@0 Declares Protocol@8",
            "File@0 Declares Type@12",
            "Protocol@8 Declares Method@9",
            "Type@12 Declares Method@13"
        ]
    );
    assert_eq!(
        direct,
        [
            "examples()@11 Overloads.swift:12 format(\"три\") -> format(_:)@10",
            "render()@17 DirectCalls.swift:17 draw() -> draw()@13",
            "show(_:)@20 DirectCalls.swift:20 screen.render() -> render()@17",
            "start()@9 WorkspaceModules/Client/Code.swift:9 serviceMessage() -> serviceMessage()@8",
            "{}@12 Overloads.swift:12 format($0) -> format(_:)@9"
        ]
    );
    assert_eq!(possible, [(21, "item.render()".to_owned(), 17)]);
    assert_eq!(unresolved, ["String(value)", "[1, 2].map { format($0) }"]);
}
