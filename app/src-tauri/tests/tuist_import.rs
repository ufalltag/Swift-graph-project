//
//  tuist_import.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use std::{
    fs,
    path::{Path, PathBuf},
};
use swift_graph::tuist::import_tuist;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/TuistModules")
        .canonicalize()
        .unwrap()
}

#[test]
fn generated_targets_match_manifest_and_own_their_sources() {
    let root = fixture();
    for input in [root.clone(), root.join("Project.swift")] {
        let projects = import_tuist(&input).unwrap();
        assert_eq!(projects.len(), 1);
        let project = &projects[0];
        assert_eq!(project.targets.len(), 2);
        let target = |name| project.targets.iter().find(|t| t.name == name).unwrap();
        let domain = target("Domain");
        let feature = target("Feature");
        assert!(domain.dependencies.is_empty());
        assert_eq!(feature.dependencies, std::slice::from_ref(&domain.id));
        for (module, source) in [
            (domain, "Domain/Item.swift"),
            (feature, "Feature/Title.swift"),
        ] {
            let paths: Vec<_> = module
                .files
                .iter()
                .filter_map(|id| project.entries[id].path.as_ref())
                .filter(|path| path.extension().is_some_and(|ext| ext == "swift"))
                .collect();
            assert_eq!(paths, [&root.join(source)]);
            assert!(paths[0].is_file());
        }
    }
}

#[test]
fn missing_generation_and_ambiguous_outputs_have_distinct_remedies() {
    let root = std::env::temp_dir().join(format!("tuist-import-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    assert!(import_tuist(&root)
        .unwrap_err()
        .to_string()
        .contains("Project.swift"));
    fs::copy(fixture().join("Project.swift"), root.join("Project.swift")).unwrap();
    let error = import_tuist(&root).unwrap_err().to_string();
    assert!(error.contains("tuist generate --no-open") && error.contains(root.to_str().unwrap()));
    for name in ["One.xcodeproj", "Two.xcodeproj"] {
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("project.pbxproj"), "").unwrap();
    }
    assert!(import_tuist(&root)
        .unwrap_err()
        .to_string()
        .contains("несколько .xcodeproj"));
    fs::write(root.join("Workspace.swift"), "").unwrap();
    assert!(import_tuist(&root)
        .unwrap_err()
        .to_string()
        .contains("tuist generate"));
    std::os::unix::fs::symlink(
        fixture().join("TuistModules.xcworkspace"),
        root.join("Example.xcworkspace"),
    )
    .unwrap();
    let projects = import_tuist(&root).unwrap();
    assert_eq!(projects[0].path, fixture().join("TuistModules.xcodeproj"));
    fs::remove_dir_all(root).unwrap();
}
