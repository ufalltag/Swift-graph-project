//
//  workspace.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
use crate::xcode::{import_project, ImportError, Project};
use quick_xml::{events::Event, Reader};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub path: PathBuf,
    pub projects: Vec<Project>,
}
/// Project-scoped key: PBX ID for Xcode, target name for Geko graph exports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct TargetId {
    pub project: PathBuf,
    pub target: String,
}
impl Workspace {
    pub fn owners(&self, file: &Path) -> Vec<TargetId> {
        let Ok(file) = file.canonicalize() else {
            return vec![];
        };
        self.projects
            .iter()
            .flat_map(|p| {
                p.targets
                    .iter()
                    .filter(|t| {
                        t.files.iter().any(|id| {
                            p.entries
                                .get(id)
                                .and_then(|e| e.path.as_ref())
                                .and_then(|v| v.canonicalize().ok())
                                .as_ref()
                                == Some(&file)
                        })
                    })
                    .map(|t| TargetId {
                        project: p.path.clone(),
                        target: t.id.clone(),
                    })
            })
            .collect()
    }
}
fn invalid(error: impl std::fmt::Display) -> ImportError {
    ImportError::Invalid(format!("Workspace: {error}"))
}
fn resolve(location: &str, group: &Path, container: &Path) -> Result<PathBuf, ImportError> {
    let (kind, path) = location
        .split_once(':')
        .ok_or_else(|| invalid("location has no prefix"))?;
    match kind {
        "group" => Ok(group.join(path)),
        "container" => Ok(container.join(path)),
        "absolute" if Path::new(path).is_absolute() => Ok(path.into()),
        _ => Err(invalid(format!("unsupported location {location}"))),
    }
}
/// Read project references, preserving nested group locations and rejecting incomplete input.
pub fn import_workspace(path: &Path) -> Result<Workspace, ImportError> {
    if path.extension().is_none_or(|e| e != "xcworkspace") {
        return Err(invalid("Expected .xcworkspace"));
    }
    let path = path.canonicalize()?;
    let base = path.parent().ok_or_else(|| invalid("missing parent"))?;
    let xml = std::fs::read_to_string(path.join("contents.xcworkspacedata"))?;
    let mut reader = Reader::from_str(&xml);
    let mut groups = vec![base.to_path_buf()];
    let mut projects = BTreeSet::new();
    let mut root = false;
    let mut depth: usize = 0;
    loop {
        let event = reader.read_event().map_err(invalid)?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.name();
                if depth == 0 {
                    if root || name.as_ref() != "Workspace" {
                        return Err(invalid("Expected single Workspace root"));
                    }
                    root = true;
                }
                let mut location = None;
                for attr in e.attributes() {
                    let attr = attr.map_err(invalid)?;
                    if attr.key.as_ref() == "location" {
                        location = Some(
                            attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_err(invalid)?
                                .into_owned(),
                        );
                    }
                }
                if name.as_ref() == "Group" || name.as_ref() == "FileRef" {
                    let parent = groups.last().ok_or_else(|| invalid("missing group"))?;
                    let resolved = resolve(location.as_deref().unwrap_or("group:"), parent, base)?;
                    if name.as_ref() == "Group" {
                        if !empty {
                            groups.push(resolved);
                        }
                    } else {
                        if location.is_none() {
                            return Err(invalid("FileRef missing location"));
                        }
                        if resolved.extension().is_some_and(|e| e == "xcodeproj") {
                            projects.insert(resolved.canonicalize()?);
                        }
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(e) => {
                if e.name().as_ref() == "Group" {
                    groups.pop();
                }
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("Unexpected closing element"))?;
            }
            Event::Eof => break,
            Event::DocType(_) => return Err(invalid("DOCTYPE is unsupported")),
            _ => {}
        }
    }
    if !root || depth != 0 {
        return Err(invalid("Incomplete Workspace"));
    }
    let projects = projects
        .iter()
        .map(|p| import_project(p))
        .collect::<Result<_, _>>()?;
    Ok(Workspace { path, projects })
}
