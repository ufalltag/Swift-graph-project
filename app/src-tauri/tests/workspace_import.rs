//
//  workspace_import.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
use std::path::PathBuf;
use swift_graph::workspace::import_workspace;
fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/WorkspaceModules")
}
#[test]
fn distinguishes_identical_target_names_and_ids_by_project() {
    let root = fixture();
    let workspace = import_workspace(&root.join("Modules.xcworkspace")).unwrap();
    assert_eq!(workspace.projects.len(), 2);
    for p in &workspace.projects {
        assert_eq!(p.targets.len(), 1);
        assert_eq!(p.targets[0].name, "Shared");
        assert_eq!(p.targets[0].id, "TARGET");
    }
    let client = workspace.owners(&root.join("Client/Code.swift"));
    let service = workspace.owners(&root.join("Service/Code.swift"));
    assert_eq!(client.len(), 1);
    assert_eq!(service.len(), 1);
    assert_ne!(client, service);
    assert!(client[0].project.ends_with("Client/Shared.xcodeproj"));
    assert!(service[0].project.ends_with("Service/Shared.xcodeproj"));
}
#[test]
fn rejects_invalid_workspace_and_deduplicates_project_references() {
    let temp = std::env::temp_dir().join(format!("workspace-{}.xcworkspace", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let file = temp.join("contents.xcworkspacedata");
    for xml in [
        "",
        "<Other/>",
        "<Workspace>",
        "<Workspace><Group></Workspace>",
        "<Workspace><FileRef/></Workspace>",
        "<Workspace><FileRef location='unknown:a'/></Workspace>",
        "<Workspace><FileRef location='group:missing.xcodeproj'/></Workspace>",
    ] {
        std::fs::write(&file, xml).unwrap();
        assert!(import_workspace(&temp).is_err(), "{xml}");
    }
    let path = fixture()
        .join("Client/Shared.xcodeproj")
        .canonicalize()
        .unwrap();
    std::fs::write(&file,format!("<Workspace><FileRef location='absolute:{}'/><FileRef location='absolute:{}'/></Workspace>",path.display(),path.display())).unwrap();
    assert_eq!(import_workspace(&temp).unwrap().projects.len(), 1);
    std::fs::remove_dir_all(temp).unwrap();
}
#[test]
#[ignore = "requires fresh Swift index; run commands from fixtures/WorkspaceModules/README.md"]
fn indexed_call_crosses_imported_project_boundary() {
    let root = fixture();
    let workspace = import_workspace(&root.join("Modules.xcworkspace")).unwrap();
    let output =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../DerivedData/workspace-modules");
    let read = |name| -> Vec<serde_json::Value> {
        std::fs::read_to_string(output.join(name))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap()["payload"].clone())
            .collect()
    };
    let client = read("client.jsonl");
    let service = read("service.jsonl");
    let calls: Vec<_> = client
        .iter()
        .filter(|v| v["role"] == "call" && v["name"] == "serviceMessage()")
        .collect();
    assert_eq!(calls.len(), 1);
    let call = calls[0];
    let definitions: Vec<_> = service
        .iter()
        .filter(|v| v["role"] == "definition" && v["usr"] == call["usr"])
        .collect();
    assert_eq!(definitions.len(), 1);
    let definition = definitions[0];
    assert_eq!(call["module"], "ClientModule");
    assert_eq!(definition["module"], "ServiceModule");
    assert_eq!(call["line"], 9);
    assert_eq!(definition["line"], 8);
    let from = workspace.owners(std::path::Path::new(call["file"].as_str().unwrap()));
    let to = workspace.owners(std::path::Path::new(definition["file"].as_str().unwrap()));
    assert_eq!(from.len(), 1);
    assert_eq!(to.len(), 1);
    assert_ne!(from[0], to[0]);
    println!(
        "{}: Client/Code.swift:9 -> Service/Code.swift:8; distinct imported target identities",
        call["usr"]
    );
}
