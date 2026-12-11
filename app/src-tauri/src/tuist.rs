//
//  tuist.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use crate::{
    workspace::import_workspace,
    xcode::{import_project, ImportError, Project},
};
use std::path::Path;

/// Import generated Xcode metadata without evaluating Swift manifests.
/// An explicit manifest selects its scope when both manifests exist.
pub fn import_tuist(input: &Path) -> Result<Vec<Project>, ImportError> {
    let path = input.canonicalize()?;
    let manifest = if path.is_dir() {
        let workspace = path.join("Workspace.swift");
        if workspace.is_file() {
            workspace
        } else {
            path.join("Project.swift")
        }
    } else {
        path
    };
    let (extension, metadata) = match manifest.file_name().and_then(|n| n.to_str()) {
        Some("Project.swift") if manifest.is_file() => ("xcodeproj", "project.pbxproj"),
        Some("Workspace.swift") if manifest.is_file() => {
            ("xcworkspace", "contents.xcworkspacedata")
        }
        _ => {
            return Err(ImportError::Invalid(
                "Укажите Project.swift, Workspace.swift или папку с манифестом Tuist".into(),
            ))
        }
    };
    let root = manifest
        .parent()
        .ok_or_else(|| ImportError::Invalid("Нет каталога манифеста".into()))?;
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let file = entry?.path();
        if file.extension().is_some_and(|ext| ext == extension) && file.join(metadata).is_file() {
            candidates.push(file);
        }
    }
    let generated = match candidates.as_slice() {
        [one] => one,
        [] => return Err(ImportError::Invalid(format!(
            "Не найден .{extension}. В каталоге {} выполните `tuist generate --no-open` и повторите импорт.", root.display()
        ))),
        _ => return Err(ImportError::Invalid(format!(
            "В {} несколько .{extension}. Укажите нужный файл для прямого импорта Xcode.", root.display()
        ))),
    };
    let result = if extension == "xcodeproj" {
        import_project(generated).map(|project| vec![project])
    } else {
        import_workspace(generated).map(|workspace| workspace.projects)
    };
    result.map_err(|error| {
        ImportError::Invalid(format!(
            "Не удалось импортировать {}. {error}. Проверьте проект и повторите `tuist generate --no-open` в {}.",
            generated.display(), root.display()
        ))
    })
}
