use crate::{repo::Result, Project};
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

fn allowed(version: &str, url: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len()==3&&parts.iter().all(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit()))&&url==format!("https://github.com/hrishi-git/kalasetu/releases/download/v{version}/KalaSetu_{version}_x64_en-US.msi")
}
async fn latest(app: &AppHandle) -> Result<Option<tauri_plugin_updater::Update>> {
    let updater = app
        .updater_builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|_| "Could not load update settings.")?;
    let update = updater
        .check()
        .await
        .map_err(|_| "Cannot reach the KalaSetu release feed. Try again later.")?;
    if update
        .as_ref()
        .is_some_and(|u| !allowed(&u.version, u.download_url.as_str()))
    {
        return Err("Update source is not a recognized KalaSetu release.".into());
    }
    Ok(update)
}
#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<Option<String>> {
    Ok(latest(&app).await?.map(|u| u.version))
}
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    project: State<'_, Project>,
    version: String,
) -> Result<()> {
    let _guard = project.2.lock().await;
    let update = latest(&app)
        .await?
        .filter(|u| u.version == version)
        .ok_or("The release changed. Check again.")?;
    if rfd::AsyncMessageDialog::new().set_title("KalaSetu by TPlusPlus").set_description(format!("Download and install KalaSetu {version}? KalaSetu will close after it verifies the update signature. Save your work first.")).set_buttons(rfd::MessageButtons::YesNo).show().await!=rfd::MessageDialogResult::Yes{return Ok(())}
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "Download or signature verification failed. The update was not installed.")?;
    update
        .install(bytes)
        .map_err(|_| "Could not start the installer.".into())
}
#[test]
#[ignore = "requires signed MSI and manifest"]
fn verify_release_bundle() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use minisign_verify::{PublicKey, Signature};
    use std::fs;
    let decode = |s: &str| String::from_utf8(STANDARD.decode(s.trim()).unwrap()).unwrap();
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/bundle/msi");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("latest.json")).unwrap()).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(manifest["version"], version);
    let platform = &manifest["platforms"]["windows-x86_64"];
    let url = platform["url"].as_str().unwrap();
    assert!(allowed(version, url));
    let mut data = fs::read(dir.join(url.rsplit('/').next().unwrap())).unwrap();
    let key = PublicKey::decode(&decode(
        config["plugins"]["updater"]["pubkey"].as_str().unwrap(),
    ))
    .unwrap();
    let sig = Signature::decode(&decode(platform["signature"].as_str().unwrap())).unwrap();
    key.verify(&data, &sig, true).unwrap();
    assert!(sig
        .trusted_comment()
        .split('\t')
        .any(|s| s == format!("version:{version}")));
    data[0] ^= 1;
    assert!(key.verify(&data, &sig, true).is_err());
}
#[test]
fn only_versioned_project_installers() {
    let file="https://github.com/hrishi-git/kalasetu/releases/download/v0.10.0/KalaSetu_0.10.0_x64_en-US.msi";
    assert!(allowed("0.10.0", file));
    assert!(!allowed("0.11.0", file));
    assert!(!allowed(
        "0.10.0",
        &file.replace("github.com", "example.org")
    ));
    assert!(!allowed("0.10.0", &format!("{file}?other")));
}
