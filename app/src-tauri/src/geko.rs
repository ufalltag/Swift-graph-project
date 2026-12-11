//
//  geko.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use crate::{workspace::TargetId, xcode::ImportError};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct Module {
    pub id: TargetId,
    pub is_external: bool,
    pub sources: Vec<PathBuf>,
    pub dependencies: Vec<TargetId>,
    pub other_dependencies: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Export {
    path: PathBuf,
    projects: BTreeMap<PathBuf, Project>,
}

#[derive(Deserialize)]
struct Project {
    #[serde(rename = "isExternal")]
    external: bool,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    sources: Vec<PathBuf>,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Reference {
    Target { name: String },
    Project { path: PathBuf, target: String },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Dependency {
    Module(Reference),
    Other(serde_json::Value),
}

/// Read a full `geko graph` export placed at its project root.
/// Geko records absolute paths. Only relocate paths inside the exported root.
pub fn import_geko(root: &Path) -> Result<Vec<Module>, ImportError> {
    let root = root.canonicalize()?;
    let file = root.join("graph.json");
    if !file.is_file() {
        return Err(ImportError::Invalid(format!(
            "В каталоге {} выполните geko graph --no-open --format json --output-path \"$PWD\"",
            root.display()
        )));
    }
    let export: Export = serde_json::from_slice(&fs::read(file)?)?;
    let relocate = |path: PathBuf| match path.strip_prefix(&export.path) {
        Ok(relative) => root.join(relative),
        Err(_) => path,
    };
    let mut ids = BTreeSet::new();
    let mut modules = Vec::new();
    for (path, project) in export.projects {
        let project_path = relocate(path);
        for target in project.targets {
            let id = TargetId {
                project: project_path.clone(),
                target: target.name,
            };
            if !ids.insert(id.clone()) {
                return Err(ImportError::Invalid(format!(
                    "Повторный таргет Geko {id:?}"
                )));
            }
            let mut module = Module {
                id,
                is_external: project.external,
                sources: target.sources.into_iter().map(relocate).collect(),
                dependencies: Vec::new(),
                other_dependencies: Vec::new(),
            };
            for dependency in target.dependencies {
                let target = match dependency {
                    Dependency::Module(Reference::Target { name }) => TargetId {
                        project: project_path.clone(),
                        target: name,
                    },
                    Dependency::Module(Reference::Project { path, target }) => TargetId {
                        project: relocate(path),
                        target,
                    },
                    Dependency::Other(value) => {
                        if value.get("project").is_some() || value.get("target").is_some() {
                            return Err(ImportError::Invalid(format!(
                                "Некорректная ссылка Geko {value}"
                            )));
                        }
                        module.other_dependencies.push(value);
                        continue;
                    }
                };
                module.dependencies.push(target);
            }
            modules.push(module);
        }
    }
    for dependency in modules.iter().flat_map(|m| &m.dependencies) {
        if !ids.contains(dependency) {
            return Err(ImportError::Invalid(format!(
                "Нет таргета {dependency:?}. Повторите geko graph без фильтров."
            )));
        }
    }
    Ok(modules)
}
