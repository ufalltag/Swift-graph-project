//
//  xcode_import.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
use std::path::Path;
use swift_graph::xcode::import_project;
#[test]
fn control_flow_membership_and_shared_file() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ControlFlow/ControlFlow.xcodeproj");
    let p = import_project(&source).unwrap();
    assert_eq!(
        p.targets
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["ControlFlow", "ControlFlowTests", "ControlFlowUITests"]
    );
    assert_eq!(
        p.targets.iter().map(|t| t.files.len()).collect::<Vec<_>>(),
        [3, 1, 1]
    );
    assert!(p.targets[0].dependencies.is_empty());
    for t in &p.targets[1..] {
        assert_eq!(t.dependencies, [p.targets[0].id.clone()]);
    }
    let mut paths: Vec<_> = p
        .entries
        .values()
        .filter(|e| e.kind == "PBXFileReference" && e.path.is_some())
        .map(|e| {
            e.path
                .as_ref()
                .unwrap()
                .strip_prefix(source.parent().unwrap().canonicalize().unwrap())
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "Sources/AppDelegate.swift",
            "Sources/ExamplesViewController.swift",
            "Sources/Scenarios.swift",
            "Tests/ScenariosTests.swift",
            "UITests/EventTests.swift"
        ]
    );
    assert_eq!(
        p.entries.values().filter(|e| e.kind == "PBXGroup").count(),
        5
    );
    let temp = std::env::temp_dir().join(format!("shared-{}.xcodeproj", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let text = std::fs::read_to_string(source.join("project.pbxproj"))
        .unwrap()
        .replace(
            "files = (000000000000000000000010,)",
            "files = (000000000000000000000010,000000000000000000000007,)",
        );
    std::fs::write(temp.join("project.pbxproj"), text).unwrap();
    let shared = import_project(&temp).unwrap();
    assert!(shared.targets[0]
        .files
        .contains(&"000000000000000000000003".into()));
    assert!(shared.targets[1]
        .files
        .contains(&"000000000000000000000003".into()));
    std::fs::remove_dir_all(temp).unwrap();
}
#[test]
fn rejects_missing_project() {
    assert!(import_project(Path::new("missing.xcodeproj")).is_err());
    assert!(import_project(Path::new("wrong.txt")).is_err());
}
