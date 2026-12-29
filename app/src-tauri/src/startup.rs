//
//  startup.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

use crate::{
    analysis,
    codex::mcp::{close_snapshot, Selection},
    store::Store,
};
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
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

const RECENT_LIMIT: usize = 10;
const STALE: &str = "Список проектов изменился. Откройте его снова.";

#[derive(Serialize, Deserialize)]
pub struct History {
    // The top-level choice remains readable by 14.1.
    #[serde(flatten)]
    current: LastWorkspace,
    #[serde(default)]
    recent: Vec<LastWorkspace>,
}

impl LastWorkspace {
    fn identity(&self) -> Option<(&Path, Option<&Path>)> {
        match self {
            Self::Example => None,
            Self::Folder { path } => Some((path, None)),
            Self::Snapshot {
                root, path, local, ..
            } => Some((Path::new(root), (!local).then_some(path.as_path()))),
        }
    }
}

impl History {
    fn select(&mut self, choice: LastWorkspace) {
        if let Some(key) = choice.identity() {
            self.recent.retain(|entry| entry.identity() != Some(key));
            self.recent.insert(0, choice.clone());
            self.recent.truncate(RECENT_LIMIT);
        }
        self.current = choice;
    }

    fn resolve(&self, requested: LastWorkspace) -> Result<LastWorkspace, &'static str> {
        if !self.recent.contains(&requested) {
            return Err(STALE);
        }
        validate(&requested)?;
        Ok(requested)
    }
}

fn history(file: &Path) -> Result<History, &'static str> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(History {
                current: LastWorkspace::Example,
                recent: vec![],
            })
        }
        Err(_) => return Err(INVALID),
    };
    let mut list: History = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    // Import a single saved choice from 14.1 without touching the file at startup.
    if list.recent.is_empty() {
        list.select(list.current.clone());
    }
    Ok(list)
}

fn save(file: &Path, choice: &LastWorkspace) -> Result<(), &'static str> {
    // A deliberate new choice can recover a damaged settings file.
    let mut list = history(file).unwrap_or(History {
        current: LastWorkspace::Example,
        recent: vec![],
    });
    list.select(choice.clone());
    let dir = file.parent().ok_or(WRITE)?;
    fs::create_dir_all(dir).map_err(|_| WRITE)?;
    let temp = tempfile::NamedTempFile::new_in(dir).map_err(|_| WRITE)?;
    serde_json::to_writer(temp.as_file(), &list).map_err(|_| WRITE)?;
    temp.persist(file).map_err(|_| WRITE)?;
    Ok(())
}

fn read(file: &Path) -> Result<LastWorkspace, &'static str> {
    let choice = history(file)?.current;
    validate(&choice)?;
    Ok(choice)
}

fn validate(choice: &LastWorkspace) -> Result<(), &'static str> {
    match choice {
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
    Ok(())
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
pub async fn recent_workspaces(app: tauri::AppHandle) -> Result<History, &'static str> {
    let file = file(&app)?;
    tokio::task::spawn_blocking(move || history(&file))
        .await
        .map_err(|_| INVALID)?
}

#[tauri::command]
pub async fn switch_workspace(
    app: tauri::AppHandle,
    selection: State<'_, Mutex<Selection>>,
    choice: LastWorkspace,
) -> Result<(), &'static str> {
    let file = file(&app)?;
    let (file, choice) = tokio::task::spawn_blocking(move || {
        // The example remains a recovery path even with a damaged profile.
        let choice = match choice {
            LastWorkspace::Example => LastWorkspace::Example,
            project => history(&file)?.resolve(project)?,
        };
        Ok::<_, &'static str>((file, choice))
    })
    .await
    .map_err(|_| INVALID)??;
    close_snapshot(selection).await?;
    tokio::task::spawn_blocking(move || save(&file, &choice))
        .await
        .map_err(|_| WRITE)?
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

    #[test]
    fn migrate_switch_and_keep_same_named_projects_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workspace-v1.json");
        let project = |parent: &str| {
            let path = dir.path().join(parent).join("Library");
            fs::create_dir_all(&path).unwrap();
            LastWorkspace::Folder { path }
        };
        let a = project("one");
        let b = project("two");
        fs::write(&file, serde_json::to_vec(&a).unwrap()).unwrap();
        assert_eq!(history(&file).unwrap().recent, [a.clone()]);
        save(&file, &b).unwrap();
        let list = history(&file).unwrap();
        assert_eq!(list.resolve(project("unknown")), Err(STALE));
        save(&file, &list.resolve(a.clone()).unwrap()).unwrap();
        save(&file, &LastWorkspace::Example).unwrap();
        let list = history(&file).unwrap();
        assert_eq!(list.current, LastWorkspace::Example);
        assert_eq!(list.recent, [a.clone(), b.clone()]);
        fs::remove_dir(dir.path().join("one/Library")).unwrap();
        assert!(list.resolve(a).is_err());
        assert_eq!(list.resolve(b.clone()), Ok(b));
        assert_eq!(read(&file), Ok(LastWorkspace::Example));
    }

    #[test]
    fn local_snapshot_replaces_folder_but_external_databases_are_independent() {
        let mut list = History {
            current: LastWorkspace::Example,
            recent: vec![],
        };
        let snapshot = |base: &str, local, snapshot| LastWorkspace::Snapshot {
            path: base.into(),
            local,
            snapshot,
            root: "/Projects/Library".into(),
        };
        list.select(LastWorkspace::Folder {
            path: "/Projects/Library".into(),
        });
        list.select(snapshot("local", true, 1));
        list.select(snapshot("one", false, 1));
        list.select(snapshot("two", false, 1));
        list.select(snapshot("local", true, 2));
        assert_eq!(
            list.recent,
            [
                snapshot("local", true, 2),
                snapshot("two", false, 1),
                snapshot("one", false, 1)
            ]
        );
        for n in 0..15 {
            list.select(LastWorkspace::Folder {
                path: format!("/project/{n}").into(),
            });
        }
        assert_eq!(list.recent.len(), RECENT_LIMIT);
    }
}
