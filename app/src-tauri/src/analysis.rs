//
//  analysis.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

use crate::{
    agent::Agent,
    codex, direct, geko,
    graph::{NodeKind, Record},
    store::Store,
    tuist, workspace, xcode,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{Manager, State};
use tokio::{process::Command, task::spawn_blocking, time::timeout};

type Error = Box<dyn std::error::Error + Send + Sync>;

struct Module {
    key: String,
    name: String,
    files: Vec<PathBuf>,
}

fn import(root: &Path) -> Result<Vec<Module>, Error> {
    let mut modules = vec![];
    if root.join("Geko").is_dir() || root.join("graph.json").is_file() {
        for m in geko::import_geko(root)?
            .into_iter()
            .filter(|m| !m.is_external)
        {
            modules.push(Module {
                key: format!(
                    "{}:{}",
                    m.id.project.strip_prefix(root)?.display(),
                    m.id.target
                ),
                name: m.id.target,
                files: m.sources,
            });
        }
    } else {
        let projects =
            if root.join("Workspace.swift").is_file() || root.join("Project.swift").is_file() {
                tuist::import_tuist(root)?
            } else {
                let paths = fs::read_dir(root)?
                    .map(|e| e.map(|e| e.path()))
                    .collect::<Result<Vec<_>, _>>()?;
                let candidates = |ext: &str| {
                    paths
                        .iter()
                        .filter(|p| p.extension().is_some_and(|s| s == ext))
                        .cloned()
                        .collect::<Vec<_>>()
                };
                match candidates("xcworkspace").as_slice() {
                    [path] => workspace::import_workspace(path)?.projects,
                    [] => match candidates("xcodeproj").as_slice() {
                        [path] => vec![xcode::import_project(path)?],
                        [] => return Err(
                            "В папке нет проекта Xcode, workspace или манифеста Tuist или Geko."
                                .into(),
                        ),
                        _ => {
                            return Err(
                                "В папке несколько проектов. Объедините их в workspace.".into()
                            )
                        }
                    },
                    _ => {
                        return Err(
                            "В папке несколько workspace. Выберите папку одного проекта.".into(),
                        )
                    }
                }
            };
        for p in projects {
            for t in p.targets {
                modules.push(Module {
                    key: format!("{}:{}", p.path.strip_prefix(root)?.display(), t.id),
                    name: t.name,
                    files: t
                        .files
                        .iter()
                        .filter_map(|id| p.entries.get(id)?.path.clone())
                        .collect(),
                });
            }
        }
    }
    for m in &mut modules {
        m.files
            .retain(|p| p.extension().is_some_and(|e| e == "swift"));
        for file in &mut m.files {
            *file = file
                .canonicalize()
                .map_err(|e| format!("{} — {e}", file.display()))?;
            if !file.starts_with(root) {
                return Err(format!("Файл вне выбранной папки — {}", file.display()).into());
            }
        }
        m.files.sort();
        m.files.dedup();
    }
    modules.retain(|m| !m.files.is_empty());
    if modules.is_empty() {
        return Err("В таргетах нет исходных файлов Swift.".into());
    }
    Ok(modules)
}

async fn run(command: &mut Command) -> Result<Vec<u8>, Error> {
    let out = timeout(
        Duration::from_secs(120),
        command.kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| "Превышено время ожидания Swift.")??;
    if !out.status.success() {
        return Err(format!(
            "Swift завершился с ошибкой {}. {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or_default()
        )
        .into());
    }
    Ok(out.stdout)
}

#[derive(serde::Serialize, Debug)]
pub struct Summary {
    snapshot: i64,
    files: usize,
    events: usize,
    transitions: usize,
    warnings: Vec<String>,
}

async fn analyze(
    root: PathBuf,
    cli: PathBuf,
    database: PathBuf,
    progress: impl Fn(String),
) -> Result<Summary, Error> {
    progress("Импортируем модули…".into());
    let (root, modules) = spawn_blocking(move || {
        if !root.is_absolute() || !root.is_dir() {
            return Err("Папка недоступна. Проверьте полный путь и права доступа.".into());
        }
        let root = root.canonicalize()?;
        let modules = import(&root)?;
        Ok::<_, Error>((root, modules))
    })
    .await??;
    let sdk =
        run(Command::new("/usr/bin/xcrun").args(["--sdk", "iphonesimulator", "--show-sdk-path"]))
            .await?;
    let sdk = std::str::from_utf8(&sdk)?.trim();
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    };
    let mut inputs = vec![];
    let mut warnings = vec![];
    let total: usize = modules.iter().map(|m| m.files.len()).sum();
    for m in modules {
        progress(format!("Строим индекс {}…", m.name));
        let temp = tempfile::tempdir()?;
        let store = temp.path().join("store");
        let index = run(Command::new("/usr/bin/xcrun")
            .args([
                "swiftc",
                "-emit-module",
                "-emit-module-path",
                temp.path()
                    .join("Output.swiftmodule")
                    .to_str()
                    .ok_or("Недопустимый путь к модулю")?,
                "-sdk",
                sdk,
                "-target",
                &format!("{arch}-apple-ios17.0-simulator"),
                "-module-name",
                &m.name,
                "-index-store-path",
            ])
            .arg(&store)
            .args(&m.files))
        .await;
        if let Err(e) = &index {
            warnings.push(format!("{} — только синтаксис. {e}", m.name));
        }
        for file in m.files {
            progress(format!("Читаем Swift · {} из {total}", inputs.len() + 1));
            let mut command = Command::new(&cli);
            command.arg("symbols").arg(&file);
            if index.is_ok() {
                command.arg(&store);
            }
            let facts = run(&mut command).await.map_err(|error| {
                let path = file.strip_prefix(&root).unwrap_or(&file);
                format!(
                    "Не удалось обработать файл {}. Проверьте доступ и кодировку UTF-8.\n{error}",
                    path.display()
                )
            })?;
            if index.is_ok() && String::from_utf8_lossy(&facts).contains(r#""record":"diagnostic""#)
            {
                warnings.push(format!("Нет полного индекса для {}", file.display()));
            }
            inputs.push(direct::Input {
                target: m.key.clone(),
                module: m.name.clone(),
                facts: std::io::Cursor::new(facts),
            });
        }
    }
    progress("Строим граф и сохраняем снимок…".into());
    spawn_blocking(move || {
        let graph = direct::build(&root, inputs)?;
        let events = graph
            .records()
            .iter()
            .filter(|r| {
                matches!(
                    r.payload,
                    Record::Node {
                        kind: NodeKind::Event,
                        ..
                    }
                )
            })
            .count();
        let transitions = graph
            .records()
            .iter()
            .filter(|r| matches!(r.payload, Record::Execution { .. }))
            .count();
        fs::create_dir_all(database.parent().ok_or("Нет папки снимков")?)?;
        let snapshot = Store::open(&database)?.save(&root, &graph)?;
        Ok(Summary {
            snapshot,
            files: total,
            events,
            transitions,
            warnings,
        })
    })
    .await?
}

pub(crate) fn database(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("graph.sqlite"))
}

#[tauri::command]
pub async fn analyze_project(
    app: tauri::AppHandle,
    agent: State<'_, Agent>,
    server: State<'_, codex::Server>,
    login: State<'_, codex::Login>,
    folder: PathBuf,
    codex: bool,
    progress: tauri::ipc::Channel<String>,
) -> Result<Summary, String> {
    agent.check_connection(&server, &login, codex).await?;
    let cli = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("swift-graph-cli");
    analyze(folder, cli, database(&app)?, |message| {
        let _ = progress.send(message);
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_missing_project() {
        let temp = tempfile::tempdir().unwrap();
        assert!(import(temp.path()).is_err());
    }

    #[tokio::test]
    async fn rejects_invalid_directory_before_creating_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("graph.sqlite");
        for root in [PathBuf::from("."), temp.path().join("missing")] {
            let error = analyze(root, PathBuf::new(), db.clone(), |_| {})
                .await
                .unwrap_err();
            assert!(error.to_string().contains("Папка недоступна"));
            assert!(!db.exists());
        }
    }

    #[tokio::test]
    #[ignore = "requires bundled Swift CLI and simulator SDK"]
    async fn retries_after_unreadable_source() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("graph.sqlite");
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cli = project.join(format!(
            "binaries/swift-graph-cli-{}-apple-darwin",
            std::env::consts::ARCH
        ));
        let fixture = project
            .join("../../fixtures/ControlFlow")
            .canonicalize()
            .unwrap();
        let root = temp.path().join("ControlFlow");
        let manifest = "ControlFlow.xcodeproj/project.pbxproj";
        fs::create_dir_all(root.join("ControlFlow.xcodeproj")).unwrap();
        fs::copy(fixture.join(manifest), root.join(manifest)).unwrap();
        for module in import(&fixture).unwrap() {
            for source in module.files {
                let copy = root.join(source.strip_prefix(&fixture).unwrap());
                fs::create_dir_all(copy.parent().unwrap()).unwrap();
                fs::copy(source, copy).unwrap();
            }
        }
        let file = "Sources/AppDelegate.swift";
        fs::write(root.join(file), [0xff]).unwrap();
        let stages = std::cell::RefCell::new(Vec::new());
        let log = |stage: String| stages.borrow_mut().push(stage);
        let failure = analyze(root.clone(), cli.clone(), db.clone(), log)
            .await
            .unwrap_err();
        let before_error = stages.take();
        assert!(failure.to_string().contains(file));
        assert!(!db.exists());

        fs::copy(fixture.join(file), root.join(file)).unwrap();
        let summary = analyze(root, cli, db.clone(), log).await.unwrap();
        let catalog =
            crate::navigator::result_fixture(Store::open_read_only(&db).unwrap(), summary.snapshot);
        assert_eq!(catalog["items"].as_array().unwrap().len(), summary.events);
        // Replay the actual CLI stages in tests/analysis-progress.mjs.
        let trace = serde_json::json!({
            "beforeError": before_error,
            "failure": failure.to_string(),
            "retry": stages.take(),
            "summary": summary,
            "catalog": catalog,
        });
        println!("analysis-trace {trace}");
        assert_eq!(summary.events, 5);
    }

    #[tokio::test]
    #[ignore = "requires bundled Swift CLI and simulator SDK"]
    async fn saves_control_flow_before_descriptions() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("graph.sqlite");
        let cli = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "binaries/swift-graph-cli-{}-apple-darwin",
            std::env::consts::ARCH
        ));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ControlFlow");
        let summary = analyze(root, cli, db.clone(), |stage| println!("{stage}"))
            .await
            .unwrap();
        println!("{summary:?}");
        assert_eq!(summary.events, 5);
        assert!(summary.transitions > 0);
        assert!(Store::open_read_only(&db)
            .unwrap()
            .graph(summary.snapshot)
            .is_ok());
    }
}
