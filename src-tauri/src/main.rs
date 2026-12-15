#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod activity;
mod history;
mod repo;
mod studio_ui;
mod timeline;
mod updates;
use base64::{engine::general_purpose::STANDARD, Engine};
use repo::{
    workflow::{self, Request, Review},
    Result, Snapshot,
};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{ipc::Channel, Manager, State};

#[derive(Default)]
struct Project(
    Mutex<Option<PathBuf>>,
    Mutex<Option<Review>>,
    tauri::async_runtime::Mutex<()>,
    Mutex<Option<workflow::reconcile::Plan>>,
    Mutex<Option<PathBuf>>,
);

mod managed;
impl Project {
    fn current(&self) -> Result<PathBuf> {
        let root = self
            .0
            .lock()
            .unwrap()
            .clone()
            .ok_or("Open a project first.")?;
        managed::check(&root, false)?;
        Ok(root)
    }
}

async fn worker<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "Task interrupted. Try again.")?
}

#[tauri::command]
async fn choose(project: State<'_, Project>, app: tauri::AppHandle) -> Result<Option<Snapshot>> {
    let _lock = project.2.lock().await;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_title("Open a trusted Git project")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let snapshot = worker(move || repo::scan(folder.path())).await?;
    remember(&app, &snapshot.root);
    project.1.lock().unwrap().take();
    project.3.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(PathBuf::from(&snapshot.root));
    Ok(Some(snapshot))
}

#[tauri::command]
async fn join(
    project: State<'_, Project>,
    app: tauri::AppHandle,
    url: String,
    account: Option<repo::accounts::Account>,
    progress: Channel<String>,
) -> Result<Option<Snapshot>> {
    let _lock = project.2.lock().await;
    workflow::validate_url(&url)?;
    if account
        .as_ref()
        .is_some_and(|a| !studio_ui::profiles(app.clone()).contains(a))
    {
        return Err("Reconnect the selected account.".into());
    }
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_title("Choose an empty folder for the project")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let snapshot = worker(move || {
        repo::reporting(progress, || {
            workflow::clone_project(folder.path(), &url, account.as_ref())
        })
    })
    .await?;
    remember(&app, &snapshot.root);
    project.1.lock().unwrap().take();
    project.3.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(PathBuf::from(&snapshot.root));
    Ok(Some(snapshot))
}

#[tauri::command]
async fn prepare(
    project: State<'_, Project>,
    mut request: Request,
    app: tauri::AppHandle,
    workspace: Option<String>,
    progress: Channel<String>,
) -> Result<Review> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    project.1.lock().unwrap().take();
    request.policy = studio_ui::workspace_policy(&app, workspace, &root)?;
    let review =
        worker(move || repo::reporting(progress, || workflow::prepare(&root, request))).await?;
    *project.1.lock().unwrap() = Some(review.clone());
    Ok(review)
}

#[tauri::command]
async fn confirm(project: State<'_, Project>, progress: Channel<String>) -> Result<String> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let review = project
        .1
        .lock()
        .unwrap()
        .take()
        .ok_or("Review your changes first.")?;
    worker(move || repo::reporting(progress, || workflow::confirm(&root, review))).await
}

#[tauri::command]
async fn reservation(
    project: State<'_, Project>,
    path: String,
    action: String,
) -> Result<Option<repo::assets::Reservation>> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || {
        if action == "lock" || action == "unlock" {
            managed::check(&root, true)?;
        }
        let result = repo::assets::reserve(&root, &path, &action)?;
        if action == "unlock" {
            workflow::studio::forget_lock(&root, &path)?
        }
        Ok(result)
    })
    .await
}

#[tauri::command]
async fn restore(project: State<'_, Project>, id: String, path: String) -> Result<bool> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let name = Path::new(&path)
        .file_name()
        .ok_or("Choose a file.")?
        .to_string_lossy();
    let Some(dest) = rfd::AsyncFileDialog::new()
        .set_title("Restore a copy under a new name")
        .set_file_name(format!("restored-{name}"))
        .save_file()
        .await
    else {
        return Ok(false);
    };
    worker(move || repo::assets::restore(&root, &id, &path, dest.path())).await?;
    Ok(true)
}

const RECENT_LIMIT: usize = 5;

fn recent_projects(paths: Vec<String>, opened: Option<&str>) -> Vec<String> {
    let mut result = Vec::new();
    for path in opened.map(str::to_owned).into_iter().chain(paths) {
        if !result.contains(&path) {
            result.push(path);
        }
        if result.len() == RECENT_LIMIT {
            break;
        }
    }
    result
}

#[test]
fn recent_projects_migrate_and_promote_without_duplicates() {
    let old: Vec<String> = ["A", "B", "C", "D", "E", "F"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let five = recent_projects(old, None);
    assert_eq!(five, ["A", "B", "C", "D", "E"]);
    let promoted = recent_projects(five, Some("D"));
    assert_eq!(promoted, ["D", "A", "B", "C", "E"]);
    assert_eq!(
        recent_projects(promoted, Some("G")),
        ["G", "D", "A", "B", "C"]
    );
}

fn read_recent(app: &tauri::AppHandle) -> Vec<String> {
    let paths = app
        .path()
        .app_local_data_dir()
        .ok()
        .and_then(|p| std::fs::read(p.join("recent.json")).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    recent_projects(paths, None)
}
fn remember(app: &tauri::AppHandle, root: &str) {
    let paths = recent_projects(read_recent(app), Some(root));
    write_recent(app, &paths);
}
fn write_recent(app: &tauri::AppHandle, paths: &[String]) {
    if let Ok(dir) = app.path().app_local_data_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("recent.json"), serde_json::to_vec(&paths).unwrap());
        }
    }
}
#[tauri::command]
fn recent(app: tauri::AppHandle) -> Vec<String> {
    read_recent(&app)
}
#[tauri::command]
fn forget(app: tauri::AppHandle, root: String) -> Vec<String> {
    let mut paths = read_recent(&app);
    paths.retain(|p| p != &root);
    write_recent(&app, &paths);
    read_recent(&app)
}
#[tauri::command]
async fn reopen(
    project: State<'_, Project>,
    app: tauri::AppHandle,
    root: String,
) -> Result<Snapshot> {
    let _lock = project.2.lock().await;
    if !read_recent(&app).contains(&root) && !studio_ui::known_project(&app, &root) {
        return Err("Choose this folder again.".into());
    }
    let snapshot = worker(move || repo::scan(Path::new(&root))).await?;
    remember(&app, &snapshot.root);
    project.1.lock().unwrap().take();
    project.3.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(PathBuf::from(&snapshot.root));
    Ok(snapshot)
}

#[tauri::command]
async fn refresh(project: State<'_, Project>, known: Option<String>) -> Result<Option<Snapshot>> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || {
        let snapshot = repo::scan(&root)?;
        Ok((known.as_deref() != Some(snapshot.fingerprint.as_str())).then_some(snapshot))
    })
    .await
}

#[tauri::command]
async fn revision(project: State<'_, Project>, id: String) -> Result<Vec<repo::File>> {
    let root = project.current()?;
    worker(move || repo::revision_files(&root, &id)).await
}

mod editors;
mod library;
mod media;
use media::decode;
#[tauri::command]
async fn preview(project: State<'_, Project>, path: String, small: bool) -> Result<String> {
    let root = project.current()?;
    worker(move || decode(&root, &path, small)).await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Project::default())
        .setup(|app| {
            managed::init(app.path().app_data_dir()?.join("studio-devices"))?;
            Ok(())
        })
        .manage(activity::Recorder::default())
        .on_webview_event(|webview, event| {
            if let tauri::WebviewEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let [path] = paths.as_slice() {
                    *webview.state::<Project>().4.lock().unwrap() = Some(path.clone());
                    let _ = webview.eval("window.dispatchEvent(new Event('project-drop'))");
                }
            }
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let [path] = paths.as_slice() {
                    *window.state::<Project>().4.lock().unwrap() = Some(path.clone());
                    if let Some(webview) = window.get_webview_window("main") {
                        let _ = webview.eval("window.dispatchEvent(new Event('project-drop'))");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            updates::check_updates,
            managed::connect_studio,
            managed::studio_copies,
            managed::review_cleanup,
            updates::install_update,
            editors::editor_targets,
            editors::choose_editor,
            editors::launch_editor,
            library::library,
            activity::desktop_notice,
            activity::start_log,
            activity::stop_log,
            activity::record_event,
            timeline::file_versions,
            timeline::team_versions,
            timeline::version_image,
            timeline::restore_token,
            timeline::recover_version,
            studio_ui::lock_owners,
            studio_ui::open_drop,
            studio_ui::workspaces,
            studio_ui::workspace_edit,
            studio_ui::local_branches,
            studio_ui::branch_action,
            studio_ui::profiles,
            studio_ui::browse,
            studio_ui::disconnect,
            studio_ui::sync_status,
            studio_ui::automatic,
            studio_ui::reserve_edits,
            studio_ui::backup_list,
            studio_ui::backup_copy,
            studio_ui::comparison,
            studio_ui::side_image,
            studio_ui::export_side,
            studio_ui::resolve,
            choose,
            join,
            prepare,
            confirm,
            refresh,
            revision,
            preview,
            reservation,
            restore,
            recent,
            forget,
            reopen
        ])
        .run(tauri::generate_context!())
        .expect("Unable to launch KalaSetu");
}

#[test]
fn preview_stays_inside_project() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("art");
    std::fs::create_dir(&project).unwrap();
    for root in [dir.path(), project.as_path()] {
        image::RgbaImage::new(12, 12)
            .save(root.join("test.png"))
            .unwrap();
    }
    assert!(decode(&project, "test.png", true)
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert!(decode(&project, "../test.png", true).is_err());
}
