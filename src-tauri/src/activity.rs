use std::{fs::File, io::Write, sync::Mutex};
use tauri::State;
#[derive(Default)]
pub struct Recorder(Mutex<Option<File>>);

#[tauri::command]
pub async fn start_log(state: State<'_, Recorder>) -> Result<Option<String>, String> {
    let Some(dest) = rfd::AsyncFileDialog::new()
        .set_title("Create a new activity log")
        .add_filter("Log", &["log"])
        .set_file_name("KalaSetu.log")
        .save_file()
        .await
    else {
        return Ok(None);
    };
    begin(&state, dest.path())
}
fn begin(state: &Recorder, path: &std::path::Path) -> Result<Option<String>, String> {
    if path.extension().and_then(|s| s.to_str()) != Some("log") {
        return Err("Choose a new .log file.".into());
    }
    let mut writer = state.0.lock().unwrap();
    if writer.is_some() {
        return Err("Recording is already on.".into());
    }
    *writer = Some(
        File::create_new(path).map_err(|_| "Choose an unused filename in a writable folder.")?,
    );
    Ok(Some(path.display().to_string()))
}
#[tauri::command]
pub fn record_event(state: State<Recorder>, line: String) -> Result<(), String> {
    append(&state, &line)
}
fn append(state: &Recorder, line: &str) -> Result<(), String> {
    if line.len() > 180 || line.chars().any(char::is_control) {
        return Err("Invalid event".into());
    }
    let mut writer = state.0.lock().unwrap();
    if let Some(file) = writer.as_mut() {
        if writeln!(file, "{line}").is_err() {
            writer.take();
            return Err("Recording stopped. Check disk space.".into());
        }
    }
    Ok(())
}
#[tauri::command]
pub fn stop_log(state: State<Recorder>) {
    state.0.lock().unwrap().take();
}
#[test]
fn log_is_opt_in_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.log");
    let session = Recorder::default();
    append(&session, "ignored").unwrap();
    assert!(!path.exists());
    assert!(begin(&session, &dir.path().join("wrong.txt")).is_err());
    begin(&session, &path).unwrap();
    append(&session, "started").unwrap();
    assert!(append(&session, "invalid\nentry").is_err());
    append(&session, "finished").unwrap();
    session.0.lock().unwrap().take();
    append(&session, "ignored").unwrap();
    assert!(begin(&session, &path).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "started\nfinished\n"
    );
}
#[tauri::command]
pub fn desktop_notice(app: tauri::AppHandle, event: String) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    let text = match event.as_str() {
        "incoming" => "Team updates are ready to review.",
        "reservation" => "File reservations changed. Check your project.",
        "share" => "Upload completed and verified.",
        "join" => "Project downloaded.",
        "update" => "Team updates downloaded.",
        _ => return Err("Unknown notification.".into()),
    };
    app.notification()
        .builder()
        .title("KalaSetu · TPlusPlus")
        .body(text)
        .show()
        .map_err(|e| e.to_string())
}
