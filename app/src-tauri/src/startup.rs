//
//  startup.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

use crate::{analysis, codex::mcp::Selection, store::Store};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::{Manager, State};
use tokio::sync::Mutex;

const INVALID: &str = "Не удалось прочитать данные последнего проекта.";
const WRITE: &str = "Не удалось сохранить выбор проекта.";
const DATABASE: &str = "База снимков недоступна или повреждена.";
const MISSING: &str = "Выбранный снимок больше не найден в базе.";

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LastWorkspace {
    Example,
    Folder {
        path: PathBuf,
    },
    Snapshot {
        path: PathBuf,
        local: bool,
        snapshot: i64,
        root: String,
    },
}

fn file(app: &tauri::AppHandle) -> Result<PathBuf, &'static str> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| INVALID)?
        .join("workspace-v1.json"))
}

fn save(file: &Path, choice: &LastWorkspace) -> Result<(), &'static str> {
    let dir = file.parent().ok_or(WRITE)?;
    fs::create_dir_all(dir).map_err(|_| WRITE)?;
    let temp = tempfile::NamedTempFile::new_in(dir).map_err(|_| WRITE)?;
    serde_json::to_writer(temp.as_file(), choice).map_err(|_| WRITE)?;
    temp.persist(file).map_err(|_| WRITE)?;
    Ok(())
}

fn read(file: &Path) -> Result<LastWorkspace, &'static str> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(LastWorkspace::Example),
        Err(_) => return Err(INVALID),
    };
    let choice = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    match &choice {
        LastWorkspace::Example => (),
        LastWorkspace::Folder { path } => check_folder(path)?,
        LastWorkspace::Snapshot {
            path,
            snapshot,
            root,
            local,
        } => {
            if snapshot_root(path, *snapshot)? != *root {
                return Err(MISSING);
            }
            if *local {
                check_folder(Path::new(root))?;
            }
        }
    }
    Ok(choice)
}

fn check_folder(path: &Path) -> Result<(), &'static str> {
    if path.is_absolute() && fs::read_dir(path).is_ok() {
        Ok(())
    } else {
        Err("Папка проекта удалена, перемещена или недоступна.")
    }
}

fn snapshot_root(path: &Path, snapshot: i64) -> Result<String, &'static str> {
    Store::open_read_only(path)
        .and_then(|store| store.snapshots())
        .map_err(|_| DATABASE)?
        .into_iter()
        .find(|(id, _)| *id == snapshot)
        .map(|(_, root)| root)
        .ok_or(MISSING)
}

#[tauri::command]
pub async fn restore_workspace(
    app: tauri::AppHandle,
    selection: State<'_, Mutex<Selection>>,
) -> Result<LastWorkspace, &'static str> {
    let file = file(&app)?;
    let last = tokio::task::spawn_blocking(move || read(&file))
        .await
        .map_err(|_| INVALID)??;
    if let LastWorkspace::Snapshot {
        path,
        local: false,
        snapshot,
        ..
    } = &last
    {
        selection
            .lock()
            .await
            .restore_preview(path.clone(), *snapshot);
    }
    Ok(last)
}

#[tauri::command]
pub async fn remember_workspace(
    app: tauri::AppHandle,
    selection: State<'_, Mutex<Selection>>,
    folder: Option<PathBuf>,
    snapshot: Option<i64>,
    local: Option<bool>,
) -> Result<(), &'static str> {
    let file = file(&app)?;
    let choice = match (folder, snapshot, local) {
        (None, None, None) => LastWorkspace::Example,
        (Some(path), None, None) => LastWorkspace::Folder { path },
        (None, Some(snapshot), Some(local)) => {
            let path = if local {
                analysis::database(&app).map_err(|_| DATABASE)?
            } else {
                selection
                    .lock()
                    .await
                    .selected_database(Some(snapshot))
                    .ok_or(MISSING)?
            };
            return tokio::task::spawn_blocking(move || {
                let root = snapshot_root(&path, snapshot)?;
                save(
                    &file,
                    &LastWorkspace::Snapshot {
                        path,
                        local,
                        snapshot,
                        root,
                    },
                )
            })
            .await
            .map_err(|_| WRITE)?;
        }
        _ => return Err(INVALID),
    };
    tokio::task::spawn_blocking(move || {
        if let LastWorkspace::Folder { path } = &choice {
            check_folder(path)?;
        }
        save(&file, &choice)
    })
    .await
    .map_err(|_| WRITE)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_start_folder_and_removal() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workspace-v1.json");
        assert_eq!(read(&file), Ok(LastWorkspace::Example));
        assert!(!file.exists());
        let project = tempfile::tempdir().unwrap();
        let choice = LastWorkspace::Folder {
            path: project.path().to_owned(),
        };
        save(&file, &choice).unwrap();
        assert_eq!(read(&file), Ok(choice));
        drop(project);
        assert!(read(&file).unwrap_err().contains("Папка"));
        save(&file, &LastWorkspace::Example).unwrap();
        assert_eq!(read(&file), Ok(LastWorkspace::Example));
        fs::write(&file, "{").unwrap();
        assert_eq!(read(&file), Err(INVALID));
    }

    #[test]
    fn restore_only_the_selected_snapshot_without_creating_a_missing_database() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workspace-v1.json");
        let path = dir.path().join("external.sqlite");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE snapshots(id INTEGER, root TEXT);
            INSERT INTO snapshots VALUES (1,'/other-machine/A'),(2,'/other-machine/B');",
        )
        .unwrap();
        let choice = LastWorkspace::Snapshot {
            path: path.clone(),
            local: false,
            snapshot: 1,
            root: "/other-machine/A".into(),
        };
        save(&file, &choice).unwrap();
        assert_eq!(read(&file), Ok(choice));
        db.execute("UPDATE snapshots SET root = 'replaced' WHERE id = 1", [])
            .unwrap();
        assert_eq!(read(&file), Err(MISSING));
        drop(db);
        fs::remove_file(&path).unwrap();
        assert_eq!(read(&file), Err(DATABASE));
        assert!(!path.exists());
        fs::write(&path, "broken").unwrap();
        assert_eq!(read(&file), Err(DATABASE));
    }
}
