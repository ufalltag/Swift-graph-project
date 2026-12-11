//
//  geko_import.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use std::{
    fs,
    path::{Path, PathBuf},
};
use swift_graph::geko::import_geko;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/GekoModules")
        .canonicalize()
        .unwrap()
}

#[test]
fn imports_exact_source_owners_and_both_dependency_kinds() {
    let root = fixture();
    let modules = import_geko(&root).unwrap();
    assert_eq!(modules.len(), 3);
    let find = |name| modules.iter().find(|m| m.id.target == name).unwrap();
    let feature = find("Feature");
    let model = find("Model");
    let formatting = find("Formatting");
    for (module, source, external) in [
        (feature, "Feature/Label.swift", false),
        (model, "Model/Count.swift", false),
        (
            formatting,
            "Formatting/Sources/Formatting/Format.swift",
            true,
        ),
    ] {
        assert_eq!(module.sources, [root.join(source)]);
        assert!(module.sources[0].is_file());
        assert_eq!(module.is_external, external);
        assert!(module.other_dependencies.is_empty());
    }
    assert_eq!(feature.id.project, root);
    assert_eq!(model.id.project, root);
    assert_eq!(formatting.id.project, root.join("Formatting"));
    assert_eq!(feature.dependencies.len(), 2);
    assert!(feature.dependencies.contains(&model.id));
    assert!(feature.dependencies.contains(&formatting.id));
    assert!(model.dependencies.is_empty() && formatting.dependencies.is_empty());
}

#[test]
fn ownership_requires_explicit_metadata_and_complete_references() {
    let root = std::env::temp_dir().join(format!("geko-import-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("graph.json");
    assert!(import_geko(&root)
        .unwrap_err()
        .to_string()
        .contains("geko graph"));
    let mut graph: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture().join("graph.json")).unwrap()).unwrap();
    let package = format!("{}/Formatting", graph["path"].as_str().unwrap());
    graph["projects"][&package]["isExternal"] = false.into();
    fs::write(&file, graph.to_string()).unwrap();
    let modules = import_geko(&root).unwrap();
    assert!(modules.iter().all(|m| !m.is_external));
    graph["projects"][&package]
        .as_object_mut()
        .unwrap()
        .remove("isExternal");
    fs::write(&file, graph.to_string()).unwrap();
    assert!(import_geko(&root)
        .unwrap_err()
        .to_string()
        .contains("isExternal"));
    graph["projects"].as_object_mut().unwrap().remove(&package);
    fs::write(&file, graph.to_string()).unwrap();
    assert!(import_geko(&root)
        .unwrap_err()
        .to_string()
        .contains("Formatting"));
    fs::remove_file(file).unwrap();
    fs::remove_dir(root).unwrap();
}
