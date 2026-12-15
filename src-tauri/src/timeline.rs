use super::{
    decode,
    repo::{self, workflow::recovery, Result},
    worker, Project,
};
use crate::history::{GitHistory, History};
use tauri::State;
static HISTORY_PREVIEW: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[tauri::command]
pub async fn file_versions(
    project: State<'_, Project>,
    path: String,
) -> Result<Vec<repo::FileVersion>> {
    let root = project.current()?;
    worker(move || GitHistory(&root).versions(&path)).await
}
#[tauri::command]
pub async fn team_versions(project: State<'_, Project>) -> Result<Vec<repo::Revision>> {
    let root = project.current()?;
    worker(move || GitHistory(&root).team()).await
}
#[tauri::command]
pub async fn version_image(
    project: State<'_, Project>,
    path: String,
    id: String,
    small: bool,
) -> Result<String> {
    let root = project.current()?;
    worker(move || {
        let _guard = HISTORY_PREVIEW.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let file = format!(
            "image.{}",
            std::path::Path::new(&path)
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("bin")
        );
        let dest = dir.path().join(&file);
        GitHistory(&root).preview(&path, &id, &dest, small)?;
        decode(dir.path(), &file, small)
    })
    .await
}
#[tauri::command]
pub async fn restore_token(
    project: State<'_, Project>,
    path: String,
    head: String,
) -> Result<String> {
    let root = project.current()?;
    worker(move || recovery::restore_token(&root, &path, &head)).await
}
#[tauri::command]
pub async fn recover_version(
    project: State<'_, Project>,
    path: String,
    head: String,
    id: String,
    expected: String,
) -> Result<()> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || recovery::recover(&root, &path, &head, &id, &expected)).await
}
