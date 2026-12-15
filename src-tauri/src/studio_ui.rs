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
    accounts::forget("", &account)?;
    let mut list = profiles(app.clone());
    list.retain(|p| p != &account);
    save_profiles(&app, &list)?;
    Ok(list)
}
#[tauri::command]
pub async fn browse(
    app: AppHandle,
    account: Account,
    page: u32,
    options: accounts::Options,
) -> Result<Page> {
    if !matches!(options.method.as_str(), "password" | "token" | "saved") {
        return Err("Choose a sign-in method.".into());
    }
    if !options.workspace.is_empty() {
        let team = spaces(&app)?
            .into_iter()
            .find(|w| w.name == options.workspace)
            .ok_or("Select a workspace first.")?;
        if !team
            .settings
            .is_some_and(|c| c.server == account.server && c.provider != "other")
        {
            return Err("Workspace server changed. Reopen Workspaces.".into());
        }
    }
    let remember = options.remember || account.server == "https://github.com";
    let result = worker(move || accounts::browse(account, page, options)).await?;
    if !remember {
        return Ok(result);
    }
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
pub async fn reserve_edits(
    project: State<'_, Project>,
    app: AppHandle,
    workspace: Option<String>,
    expected: String,
) -> Result<Vec<String>> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    let policy = workspace_policy(&app, workspace, &root)?;
    worker(move || {
        crate::managed::check(&root, true)?;
        studio::reserve_edits(&root, &policy)
    })
    .await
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

#[tauri::command]
pub async fn local_branches(
    project: State<'_, Project>,
    expected: String,
) -> Result<Vec<repo::Branch>> {
    let _guard = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    worker(move || repo::branches(&root)).await
}
#[tauri::command]
pub async fn branch_action(
    project: State<'_, Project>,
    expected: String,
    change: repo::BranchChange,
) -> Result<String> {
    let _guard = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    project.1.lock().unwrap().take();
    project.3.lock().unwrap().take();
    worker(move || repo::change_branch(&root, change)).await
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct WorkspaceSettings {
    #[serde(default)]
    policy: repo::workflow::Policy,
    vcs: String,
    provider: String,
    server: String,
}
impl WorkspaceSettings {
    fn validate(mut self) -> Result<Self> {
        self.policy.validate()?;
        if self.vcs != "git" || !matches!(self.provider.as_str(), "github" | "gitea" | "other") {
            return Err("Unsupported version control system or provider.".into());
        }
        if self.provider == "github" {
            self.server = "https://github.com".into();
        } else {
            self.server = accounts::server(&self.server)?
                .origin()
                .ascii_serialization();
            if self.server == "https://github.com" {
                return Err("Choose GitHub for github.com.".into());
            }
        }
        Ok(self)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Workspace {
    #[serde(default)]
    settings: Option<WorkspaceSettings>,
    name: String,
    projects: Vec<String>,
    accounts: Vec<Account>,
}
fn spaces(app: &AppHandle) -> Result<Vec<Workspace>> {
    let file = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("workspaces.json");
    if !file.exists() {
        return Ok(vec![]);
    }
    serde_json::from_slice(&fs::read(file).map_err(|e| e.to_string())?)
        .map_err(|_| "Cannot read saved workspaces.".into())
}
pub fn known_project(app: &AppHandle, root: &str) -> bool {
    spaces(app).is_ok_and(|all| all.iter().any(|w| w.projects.iter().any(|p| p == root)))
}
#[tauri::command]
pub fn workspaces(app: AppHandle) -> Result<Vec<Workspace>> {
    spaces(&app)
}
#[tauri::command]
pub async fn workspace_edit(
    app: AppHandle,
    project: State<'_, Project>,
    action: String,
    name: String,
    root: Option<String>,
    account: Option<Account>,
    settings: Option<WorkspaceSettings>,
) -> Result<Vec<Workspace>> {
    let _guard = project.2.lock().await;
    let mut all = spaces(&app)?;
    if action == "attach" {
        if let Some(path) = root.as_ref() {
            if !super::read_recent(&app).contains(path)
                && !all.iter().any(|w| w.projects.contains(path))
                && project.current().ok().as_deref() != Some(Path::new(path))
            {
                return Err("Open the project first.".into());
            }
        }
        if account
            .as_ref()
            .is_some_and(|a| !profiles(app.clone()).contains(a))
        {
            return Err("Connect the account first.".into());
        }
    }
    if action == "configure" {
        let target = all
            .iter_mut()
            .find(|w| w.name == name)
            .ok_or("Select a workspace.")?;
        target.settings = Some(settings.ok_or("Choose a server.")?.validate()?);
    } else {
        if action == "remove" {
            if let Some(a) = &account {
                accounts::forget(&name, a)?;
            }
        }
        update_spaces(&mut all, &action, &name, root, account)?;
        // Validate before persisting so a bad server cannot leave an empty shortcut.
        if action == "create" {
            if let Some(config) = settings {
                all.last_mut().ok_or("Choose a workspace.")?.settings = Some(config.validate()?);
            }
        }
    }
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(tmp.as_file(), &all).map_err(|e| e.to_string())?;
    tmp.persist(dir.join("workspaces.json"))
        .map_err(|e| e.to_string())?;
    Ok(all)
}

fn update_spaces(
    all: &mut Vec<Workspace>,
    action: &str,
    name: &str,
    root: Option<String>,
    account: Option<Account>,
) -> Result<()> {
    if !matches!(action, "create" | "attach" | "remove" | "delete")
        || (root.is_some() && account.is_some())
    {
        return Err("Invalid workspace action.".into());
    }
    let name = name.trim();
    if name.is_empty() || name.len() > 160 || name.chars().any(char::is_control) {
        return Err("Enter a short workspace name.".into());
    }
    if action == "create" {
        if all
            .iter()
            .any(|w| w.name.to_lowercase() == name.to_lowercase())
        {
            return Err("This workspace already exists.".into());
        }
        all.push(Workspace {
            name: name.to_owned(),
            ..Default::default()
        });
    } else {
        let w = all
            .iter_mut()
            .find(|w| w.name == name)
            .ok_or("Choose a workspace.")?;
        if let Some(path) = root {
            if action == "attach" {
                w.projects.retain(|p| p != &path);
                w.projects.insert(0, path);
            } else if action == "remove" {
                w.projects.retain(|p| p != &path);
            }
        } else if let Some(a) = account {
            w.accounts.retain(|p| p != &a);
            if action == "attach" {
                w.accounts.insert(0, a);
            }
        } else if action == "delete" && w.projects.is_empty() && w.accounts.is_empty() {
            all.retain(|w| w.name != name);
        } else {
            return Err("Remove shortcuts before deleting a workspace.".into());
        }
    }
    Ok(())
}

#[test]
fn workspace_membership_is_independent_and_persistent() {
    let mut all = Vec::new();
    for name in ["Studio", "Client"] {
        update_spaces(&mut all, "create", name, None, None).unwrap();
    }
    assert!(update_spaces(&mut all, "create", "studio", None, None).is_err());
    let a = Account {
        server: "https://github.com".into(),
        login: "artist".into(),
    };
    let b = Account {
        server: "https://git.example".into(),
        login: "artist".into(),
    };
    for profile in [&a, &b, &a] {
        update_spaces(&mut all, "attach", "Studio", None, Some(profile.clone())).unwrap();
    }
    update_spaces(&mut all, "attach", "Client", None, Some(b.clone())).unwrap();
    for name in ["Studio", "Client"] {
        update_spaces(&mut all, "attach", name, Some("Art".into()), None).unwrap();
    }
    update_spaces(&mut all, "remove", "Client", Some("Art".into()), None).unwrap();
    update_spaces(&mut all, "remove", "Client", None, Some(b)).unwrap();
    assert!(update_spaces(&mut all, "delete", "Studio", None, None).is_err());
    let restored: Vec<Workspace> =
        serde_json::from_slice(&serde_json::to_vec(&all).unwrap()).unwrap();
    assert_eq!(restored[0].accounts.len(), 2);
    assert_eq!(restored[0].projects, ["Art"]);
    assert!(restored[1].accounts.is_empty() && restored[1].projects.is_empty());
}
#[test]
fn workspace_settings_upgrade_and_validate() {
    let saved: Workspace =
        serde_json::from_str(r#"{"name":"Team","projects":["art"],"accounts":[]}"#).unwrap();
    assert!(saved.settings.is_none());
    let setup = |url: &str| {
        WorkspaceSettings {
            vcs: "git".into(),
            provider: "gitea".into(),
            server: url.into(),
            policy: Default::default(),
        }
        .validate()
    };
    assert_eq!(
        setup("https://Studio.example:8443/").unwrap().server,
        "https://studio.example:8443"
    );
    for bad in [
        "http://studio.example",
        "https://token@studio.example",
        "https://studio.example/path",
        "https://github.com",
    ] {
        assert!(setup(bad).is_err());
    }
}
pub fn workspace_policy(
    app: &AppHandle,
    workspace: Option<String>,
    root: &Path,
) -> Result<repo::workflow::Policy> {
    let Some(name) = workspace.filter(|v| !v.is_empty()) else {
        return Ok(Default::default());
    };
    let team = spaces(app)?
        .into_iter()
        .find(|w| w.name == name && w.projects.iter().any(|p| Path::new(p) == root))
        .ok_or("Workspace changed. Open the project again.")?;
    let p = team.settings.unwrap_or_default().policy;
    p.validate()?;
    Ok(p)
}
#[tauri::command]
pub async fn lock_owners(
    project: State<'_, Project>,
    expected: String,
) -> Result<BTreeMap<String, String>> {
    let _guard = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    worker(move || {
        let data: serde_json::Value = serde_json::from_str(&repo::assets::verified(&root)?)
            .map_err(|_| "Invalid reservation list.")?;
        let mut owners = BTreeMap::new();
        for key in ["ours", "theirs"] {
            for entry in data[key].as_array().ok_or("Missing reservations.")? {
                if let Some(path) = entry["path"].as_str() {
                    let owner = if key == "ours" {
                        "You"
                    } else {
                        entry["owner"]["name"].as_str().unwrap_or("Another artist")
                    };
                    owners.insert(path.to_string(), owner.to_string());
                }
            }
        }
        Ok(owners)
    })
    .await
}
