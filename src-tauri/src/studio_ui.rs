use super::{decode, remember, worker, Project};
use crate::repo::{
    self,
    accounts::{self, Account, Page},
    workflow::{reconcile, recovery, studio},
    Result, Snapshot,
};
use std::{collections::BTreeMap, fs, path::Path};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn open_drop(project: State<'_, Project>, app: AppHandle) -> Result<Snapshot> {
    let _lock = project.2.lock().await;
    let path = project
        .4
        .lock()
        .unwrap()
        .take()
        .ok_or("Drop one project folder.")?;
    let snapshot = worker(move || {
        if !path.is_dir() {
            return Err("Drop a project folder, not an individual file.".into());
        }
        repo::scan(&path)
    })
    .await?;
    remember(&app, &snapshot.root);
    project.1.lock().unwrap().take();
    project.3.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(snapshot.root.clone().into());
    Ok(snapshot)
}

#[tauri::command]
pub fn profiles(app: AppHandle) -> Vec<Account> {
    app.path()
        .app_local_data_dir()
        .ok()
        .and_then(|d| fs::read(d.join("profiles.json")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
fn save_profiles(app: &AppHandle, list: &[Account]) -> Result<()> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("profiles.json"), serde_json::to_vec(list).unwrap())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn disconnect(app: AppHandle, account: Account) -> Result<Vec<Account>> {
    let mut list = profiles(app.clone());
    list.retain(|p| p != &account);
    save_profiles(&app, &list)?;
    Ok(list)
}
#[tauri::command]
pub async fn browse(app: AppHandle, account: Account, page: u32, reconnect: bool) -> Result<Page> {
    let result = worker(move || accounts::browse(account, page, reconnect)).await?;
    let mut list = profiles(app.clone());
    list.retain(|p| {
        p != &result.account && !(p.server == result.account.server && p.login.is_empty())
    });
    list.insert(0, result.account.clone());
    save_profiles(&app, &list)?;
    Ok(result)
}
#[tauri::command]
pub async fn sync_status(project: State<'_, Project>, fresh: bool) -> Result<studio::Status> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || studio::status(&root, fresh)).await
}
#[tauri::command]
pub async fn automatic(project: State<'_, Project>, on: bool) -> Result<()> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || studio::configure(&root, on)).await
}
#[tauri::command]
pub async fn reserve_edits(project: State<'_, Project>, expected: String) -> Result<Vec<String>> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    worker(move || studio::reserve_edits(&root)).await
}
#[tauri::command]
pub async fn backup_list(project: State<'_, Project>) -> Result<Vec<recovery::Backup>> {
    let root = project.current()?;
    worker(move || recovery::list(&root)).await
}
#[tauri::command]
pub async fn backup_copy(project: State<'_, Project>, id: String) -> Result<bool> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let record = recovery::list(&root)?
        .into_iter()
        .find(|b| b.id == id)
        .ok_or("Missing backup.")?;
    let name = Path::new(&record.path)
        .file_name()
        .ok_or("Invalid name.")?
        .to_string_lossy();
    let Some(dest) = rfd::AsyncFileDialog::new()
        .set_title("Save recovered copy")
        .set_file_name(format!("recovered-{name}"))
        .save_file()
        .await
    else {
        return Ok(false);
    };
    worker(move || recovery::export(&root, &id, dest.path())).await?;
    Ok(true)
}
#[tauri::command]
pub async fn comparison(
    project: State<'_, Project>,
    branch: String,
    head: String,
) -> Result<reconcile::Plan> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    project.3.lock().unwrap().take();
    let plan = worker(move || reconcile::plan(&root, branch, head)).await?;
    *project.3.lock().unwrap() = Some(plan.clone());
    Ok(plan)
}
#[tauri::command]
pub async fn side_image(project: State<'_, Project>, path: String, mine: bool) -> Result<String> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let plan = project.3.lock().unwrap().clone().ok_or("Review again.")?;
    if !plan.conflicts.contains(&path) {
        return Err("File unavailable.".into());
    }
    worker(move || {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let id = if mine { &plan.head } else { &plan.remote };
        repo::assets::materialize(&root, id, &path, &dir.path().join("preview"))?;
        let ext = Path::new(&path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "txt"
                | "md"
                | "ini"
                | "json"
                | "toml"
                | "yaml"
                | "yml"
                | "csv"
                | "xml"
                | "gd"
                | "cs"
                | "rs"
                | "cpp"
                | "h"
                | "js"
                | "ts"
                | "py"
        ) {
            use std::io::Read;
            let mut bytes = Vec::new();
            fs::File::open(dir.path().join("preview"))
                .and_then(|f| f.take(16385).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            if bytes.contains(&0) {
                return Err("Binary file".into());
            }
            let mut text = String::from_utf8_lossy(&bytes).into_owned();
            if bytes.len() > 16384 {
                text.push_str("\n… Preview limited to 16 KiB")
            }
            return Ok(format!("text:{text}"));
        }
        decode(dir.path(), "preview", false)
    })
    .await
}
#[tauri::command]
pub async fn export_side(project: State<'_, Project>, path: String, mine: bool) -> Result<bool> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let plan = project.3.lock().unwrap().clone().ok_or("Review again.")?;
    if !plan.conflicts.contains(&path) {
        return Err("Select a conflict first.".into());
    }
    let side = if mine { "mine" } else { "team" };
    let name = Path::new(&path)
        .file_name()
        .ok_or("Invalid name.")?
        .to_string_lossy();
    let Some(dest) = rfd::AsyncFileDialog::new()
        .set_title("Save a separate copy outside the project")
        .set_file_name(format!("{side}-{name}"))
        .save_file()
        .await
    else {
        return Ok(false);
    };
    if dest
        .path()
        .parent()
        .ok_or("Choose another folder.")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err(
            "Choose a folder outside this project, so the new file will not interrupt the merge."
                .into(),
        );
    }
    worker(move || {
        repo::assets::materialize(
            &root,
            if mine { &plan.head } else { &plan.remote },
            &path,
            dest.path(),
        )
    })
    .await?;
    Ok(true)
}
#[tauri::command]
pub async fn resolve(
    project: State<'_, Project>,
    choices: BTreeMap<String, String>,
) -> Result<String> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let plan = project.3.lock().unwrap().take().ok_or("Review again.")?;
    worker(move || reconcile::combine(&root, plan, choices)).await
}
