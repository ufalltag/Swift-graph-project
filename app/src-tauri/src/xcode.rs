//
//  xcode.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use serde::Serialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Serialize)]
pub struct Project {
    pub path: PathBuf,
    pub targets: Vec<Target>,
    pub entries: BTreeMap<String, Entry>,
    pub diagnostics: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: Option<PathBuf>,
    pub kind: String,
    pub children: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub dependencies: Vec<String>,
    pub files: Vec<String>,
}
fn string<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Import explicit project membership without running build scripts or evaluating build settings.
/// IDs are scoped by `Project.path`. Files may belong to multiple targets.
pub fn import_project(path: &Path) -> Result<Project, ImportError> {
    if path.extension().is_none_or(|ext| ext != "xcodeproj") {
        return Err(ImportError::Invalid("Expected .xcodeproj directory".into()));
    }
    let path = path.canonicalize()?;
    let output = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(path.join("project.pbxproj"))
        .output()?;
    if !output.status.success() {
        return Err(ImportError::Invalid(format!(
            "plutil: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let document: Value = serde_json::from_slice(&output.stdout)?;
    let objects = &document["objects"];
    let root = &objects[string(&document, "rootObject")];
    if string(root, "isa") != "PBXProject" {
        return Err(ImportError::Invalid("Missing PBXProject root".into()));
    }
    let base = path
        .parent()
        .ok_or_else(|| ImportError::Invalid("Missing project directory".into()))?;
    let mut result = Project {
        path: path.clone(),
        targets: vec![],
        entries: BTreeMap::new(),
        diagnostics: vec![],
    };
    walk(string(root, "mainGroup"), base, base, objects, &mut result)?;
    for id in ids(root, "targets") {
        let target = &objects[&id];
        if target.is_null() {
            return Err(ImportError::Invalid(format!("Missing target {id}")));
        }
        let mut files = vec![];
        for phase in ids(target, "buildPhases") {
            for build in ids(&objects[phase], "files") {
                let file = string(&objects[&build], "fileRef");
                if !file.is_empty() {
                    files.push(file.to_owned());
                    if !result.entries.contains_key(file) {
                        result
                            .diagnostics
                            .push(format!("File {file} is outside mainGroup"));
                    }
                }
            }
        }
        files.sort();
        files.dedup();
        let dependencies = ids(target, "dependencies")
            .into_iter()
            .map(|dep| {
                let local = string(&objects[&dep], "target");
                if local.is_empty() {
                    result
                        .diagnostics
                        .push(format!("Unresolved dependency {dep}"));
                    dep
                } else {
                    local.to_owned()
                }
            })
            .collect();
        if !ids(target, "fileSystemSynchronizedGroups").is_empty() {
            result.diagnostics.push(format!(
                "Synchronized groups require expansion for target {id}"
            ));
        }
        result.targets.push(Target {
            name: string(target, "name").into(),
            id,
            dependencies,
            files,
        });
    }
    Ok(result)
}
fn walk(
    id: &str,
    parent: &Path,
    base: &Path,
    objects: &Value,
    result: &mut Project,
) -> Result<(), ImportError> {
    if result.entries.contains_key(id) {
        return Ok(());
    }
    let object = &objects[id];
    if object.is_null() {
        return Err(ImportError::Invalid(format!("Missing group/file {id}")));
    }
    let relative = string(object, "path");
    let path = match string(object, "sourceTree") {
        "<group>" | "" => Some(parent.join(relative)),
        "SOURCE_ROOT" => Some(base.join(relative)),
        "<absolute>" => Some(PathBuf::from(relative)),
        _ => None,
    }
    .filter(|_| !relative.contains("$(") && !relative.contains("${"));
    if path.is_none() {
        result.diagnostics.push(format!(
            "Unresolved path for {id}: {} / {relative}",
            string(object, "sourceTree")
        ));
    }
    let children = ids(object, "children");
    result.entries.insert(
        id.into(),
        Entry {
            name: object["name"].as_str().unwrap_or(relative).into(),
            path: path.clone(),
            kind: string(object, "isa").into(),
            children: children.clone(),
        },
    );
    for child in children {
        walk(
            &child,
            path.as_deref().unwrap_or(parent),
            base,
            objects,
            result,
        )?;
    }
    Ok(())
}
