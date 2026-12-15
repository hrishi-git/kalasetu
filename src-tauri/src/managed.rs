use crate::{
    repo::{self, Result},
    worker, Project,
};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::State;
use zeroize::Zeroizing;
static DIR: OnceLock<PathBuf> = OnceLock::new();
static COPIES: Mutex<Vec<CopyInfo>> = Mutex::new(Vec::new());
static SYNC: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());
#[derive(Serialize, Deserialize, Clone)]
pub struct CopyInfo {
    id: String,
    root: PathBuf,
    server: String,
    remote: String,
    state: String,
    write: bool,
    expires: u64,
    #[serde(default)]
    pending: String,
    #[serde(default)]
    offline: bool,
}
#[derive(Deserialize)]
struct Reply {
    secret: Option<String>,
    state: String,
    write: bool,
    ttl: u64,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn same(a: &Path, b: &Path) -> bool {
    a == b
        || a.to_string_lossy()
            .replace('\\', "/")
            .eq_ignore_ascii_case(&b.to_string_lossy().replace('\\', "/"))
}
const DB: &str = "Could not save Studio enrollment. Check disk space.";
const VAULT: &str = "Unlock Windows Credential Manager or contact your administrator.";
const NET: &str = "Studio could not verify access. Check your connection and Studio address.";
pub fn init(dir: PathBuf) -> std::io::Result<()> {
    fs::create_dir_all(&dir)?;
    for e in fs::read_dir(&dir)? {
        let p = e?.path();
        if p.extension().is_some_and(|e| e == "json") {
            let c: CopyInfo = serde_json::from_slice(&fs::read(&p)?)?;
            if c.id.len() != 64
                || !c.id.bytes().all(|b| b.is_ascii_hexdigit())
                || !c.root.is_absolute()
                || !valid_server(&c.server)
            {
                return Err(std::io::Error::other("Invalid Studio enrollment"));
            }
            COPIES.lock().unwrap().push(c);
        }
    }
    DIR.set(dir).unwrap();
    Ok(())
}
fn valid_server(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| u.scheme() == "https" && u.origin().ascii_serialization() == s)
}
fn persist(c: &CopyInfo) -> Result<()> {
    let dir = DIR.get().ok_or(DB)?;
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| DB)?;
    serde_json::to_writer(f.as_file_mut(), c).map_err(|_| DB)?;
    f.as_file().sync_all().map_err(|_| DB)?;
    f.persist(dir.join(format!("{}.json", c.id)))
        .map_err(|_| DB)?;
    let mut all = COPIES.lock().unwrap();
    all.retain(|x| x.id != c.id);
    all.push(c.clone());
    Ok(())
}
fn allowed(c: &CopyInfo, write: bool, time: u64) -> Result<()> {
    if c.state != "active" || time >= c.expires {
        return Err(
            "Studio access paused. Open Settings → Studio to check access or review cleanup."
                .into(),
        );
    }
    if write && !c.write {
        return Err("Your studio has given you read-only access to this project.".into());
    }
    Ok(())
}
pub fn check(root: &Path, write: bool) -> Result<()> {
    let current = COPIES
        .lock()
        .unwrap()
        .iter()
        .find(|c| same(root, &c.root) && c.state != "recycled")
        .cloned();
    if let Some(c) = current {
        allowed(&c, write, now())?;
        if write && (!matches_marker(&c) || repo::studio_remote(root)? != c.remote) {
            return Err("Studio cannot verify this project's original server.".into());
        }
    }
    Ok(())
}
fn entry(id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new_with_target(&format!("KalaSetu/Studio/{id}"), "KalaSetu", "Studio")
        .map_err(|_| VAULT.into())
}
fn http() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| NET.into())
}
fn apply(c: &mut CopyInfo, r: Reply) -> Result<()> {
    if !matches!(
        r.state.as_str(),
        "active" | "paused" | "blocked" | "requested" | "declined" | "recycled"
    ) || r.ttl > 604800
    {
        return Err(NET.into());
    }
    c.write = r.write && r.state == "active";
    c.state = r.state;
    c.offline = false;
    c.expires = if c.state == "active" {
        now() + r.ttl
    } else {
        0
    };
    if c.pending == c.state {
        c.pending.clear()
    }
    Ok(())
}
fn matches_marker(c: &CopyInfo) -> bool {
    let dot = c.root.join(".git");
    let marker = dot.join("kalasetu-device");
    !c.root.is_symlink()
        && !dot.is_symlink()
        && !marker.is_symlink()
        && marker
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == 64)
        && fs::read_to_string(marker).ok().as_ref() == Some(&c.id)
}
fn heartbeat(c: &mut CopyInfo) -> Result<()> {
    let token = Zeroizing::new(entry(&c.id)?.get_password().map_err(|_| VAULT)?);
    let changes = if c.state == "active" && c.expires > now() && matches_marker(c) {
        repo::studio_changes(&c.root).ok()
    } else {
        None
    };
    let res = http()?
        .post(format!("{}/v1/pulse", c.server))
        .bearer_auth(token.as_str())
        .json(&serde_json::json!({"changes":changes,"result":c.pending}))
        .send()
        .map_err(|_| NET)?;
    if matches!(res.status().as_u16(), 401 | 403) {
        c.state = "blocked".into();
        c.expires = 0;
        c.write = false;
        return Ok(());
    }
    let reply: Reply = res
        .error_for_status()
        .map_err(|_| NET)?
        .json()
        .map_err(|_| NET)?;
    apply(c, reply)?;
    if c.state == "recycled" {
        let _ = entry(&c.id)?.delete_credential();
    }
    Ok(())
}
#[tauri::command]
pub async fn studio_copies(refresh: bool) -> Result<Vec<CopyInfo>> {
    let _serial = SYNC.lock().await;
    worker(move || {
        let mut all = COPIES.lock().unwrap().clone();
        if refresh {
            for c in &mut all {
                if c.state == "recycled" && c.pending.is_empty() {
                    continue;
                }
                if heartbeat(c).is_err() {
                    c.offline = true
                }
                persist(c)?;
            }
        }
        Ok(all)
    })
    .await
}
fn confirm(title: &str, text: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
#[tauri::command]
pub async fn connect_studio(
    project: State<'_, Project>,
    server: String,
    code: String,
    expected: String,
) -> Result<()> {
    let _serial = SYNC.lock().await;
    let _lock = project.2.lock().await;
    let root = project
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or("Open your project first.")?;
    if !same(&root, Path::new(&expected))
        || !valid_server(&server)
        || code.len() != 32
        || !code.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Check the open project, Studio HTTPS address and connection code.".into());
    }
    worker(move || enroll(root, server, code)).await
}
fn enroll(root: PathBuf, server: String, code: String) -> Result<()> {
    if COPIES
        .lock()
        .unwrap()
        .iter()
        .any(|c| same(&root, &c.root) && c.state != "recycled")
    {
        return Err("This copy is already enrolled.".into());
    }
    let remote = repo::studio_remote(&root)?;
    let dot = root.join(".git");
    if !dot.is_dir() || dot.is_symlink() || dot.join("kalasetu-device").exists() {
        return Err("Choose a fresh standalone copy.".into());
    }
    if !confirm("Enroll in KalaSetu Studio",&format!("Allow {server} to manage this copy?\n{}\n\nStudio will receive the project address and change count. It can pause access in KalaSetu and request cleanup. Moving files to the Recycle Bin requires your confirmation.",root.display())){return Err("Enrollment cancelled.".into())}
    let mut reply: Reply = http()?
        .post(format!("{server}/v1/claim"))
        .json(&serde_json::json!({"code":code,"remote":remote}))
        .send()
        .map_err(|_| NET)?
        .error_for_status()
        .map_err(|_| "Check the project, server permissions and connection code.")?
        .json()
        .map_err(|_| NET)?;
    let secret = Zeroizing::new(reply.secret.take().ok_or(NET)?);
    if secret.len() != 64 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(NET.into());
    }
    let id = format!("{:x}", Sha256::digest(secret.as_bytes()));
    let mut c = CopyInfo {
        id,
        server,
        root,
        remote,
        state: String::new(),
        expires: 0,
        write: false,
        offline: false,
        pending: String::new(),
    };
    apply(&mut c, reply)?;
    entry(&c.id)?.set_password(&secret).map_err(|_| VAULT)?;
    use std::io::Write;
    let mut marker = fs::File::create_new(dot.join("kalasetu-device")).map_err(|_| DB)?;
    marker.write_all(c.id.as_bytes()).map_err(|_| DB)?;
    persist(&c)
}
fn ready(c: &CopyInfo) -> Result<()> {
    let p = &c.root;
    if p.parent().and_then(Path::parent).is_none()
        || p.is_symlink()
        || !p.is_dir()
        || !matches_marker(c)
    {
        return Err("Could not verify the original enrolled copy.".into());
    }
    repo::cleanup_ready(p, &c.remote)
}
#[tauri::command]
pub async fn review_cleanup(project: State<'_, Project>, id: String, accept: bool) -> Result<()> {
    let _serial = SYNC.lock().await;
    let _lock = project.2.lock().await;
    let c = COPIES
        .lock()
        .unwrap()
        .iter()
        .find(|c| c.id == id && c.state == "requested" && c.pending.is_empty())
        .cloned()
        .ok_or("No pending request.")?;
    let root = c.root.clone();
    let result = worker(move || handle_cleanup(c, accept)).await?;
    if result {
        let mut active = project.0.lock().unwrap();
        if active.as_ref().is_some_and(|p| same(&root, p)) {
            active.take();
        }
    }
    Ok(())
}
fn handle_cleanup(mut c: CopyInfo, accept: bool) -> Result<bool> {
    heartbeat(&mut c)?;
    if c.state != "requested" {
        persist(&c)?;
        return Err("The request has changed.".into());
    }
    if accept {
        ready(&c)?;
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose the enrolled project folder to recycle")
            .set_directory(&c.root)
            .pick_folder()
        else {
            return Ok(false);
        };
        if !same(&folder, &c.root) {
            return Err("Only the original enrolled folder can be recycled.".into());
        }
        if !confirm("Review Studio cleanup",&format!("Close all editors first. Move this entire folder including local Git history to the Windows Recycle Bin?\n{}\n\nCancel if you have work to preserve.",c.root.display())){return Ok(false)}
        ready(&c)?;
        trash::delete(&c.root).map_err(|_|"Windows could not recycle this folder. Close your editors or contact your administrator.")?;
        if c.root.try_exists().unwrap_or(true) {
            return Err("The folder is still present.".into());
        }
        c.pending = "recycled".into();
    } else {
        c.pending = "declined".into()
    }
    persist(&c)?;
    if heartbeat(&mut c).is_err() {
        c.offline = true
    }
    persist(&c)?;
    Ok(accept)
}
#[test]
fn policy_expires_and_denies_writes() {
    let mut c = CopyInfo {
        id: String::new(),
        server: String::new(),
        root: PathBuf::new(),
        remote: String::new(),
        state: "active".into(),
        write: false,
        expires: 100,
        offline: true,
        pending: String::new(),
    };
    assert!(allowed(&c, false, 99).is_ok());
    assert!(allowed(&c, true, 99).is_err());
    assert!(allowed(&c, false, 100).is_err());
    c.state = "requested".into();
    assert!(allowed(&c, false, 99).is_err());
    assert!(!valid_server("http://studio.example"));
    assert!(!valid_server("https://user@studio.example"));
    assert!(valid_server("https://studio.example"));
}
