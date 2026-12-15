use super::{
    repo::{self, Result},
    worker, Project,
};
use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
};
use tauri::{AppHandle, Manager, State};

type Apps = BTreeMap<String, PathBuf>;
const TOOLS: [&str; 7] = [
    "Godot",
    "Unity",
    "Unreal",
    "Three.js",
    "Affinity",
    "Photoshop",
    "Blender",
];
#[derive(Serialize)]
pub struct Targets {
    apps: Apps,
    projects: BTreeMap<String, Vec<String>>,
}
fn config(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("editors.json"))
}
fn apps(app: &AppHandle) -> Result<Apps> {
    let path = config(app)?;
    if !path.exists() {
        return Ok(Apps::default());
    }
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|_| "Cannot read editor settings.".into())
}
fn valid_exe(tool: &str, path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|v| v.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    if !path.is_absolute() || path.is_symlink() || !path.is_file() || !name.ends_with(".exe") {
        return false;
    }
    match tool {
        "Godot" => name.starts_with("godot"),
        "Unity" => name == "unity.exe",
        "Unreal" => matches!(name.as_str(), "unrealeditor.exe" | "ue4editor.exe"),
        "Three.js" => matches!(
            name.as_str(),
            "code.exe"
                | "code - insiders.exe"
                | "cursor.exe"
                | "webstorm64.exe"
                | "vscodium.exe"
                | "codium.exe"
                | "zed.exe"
        ),
        "Blender" => name == "blender.exe",
        "Photoshop" => name == "photoshop.exe",
        "Affinity" => matches!(
            name.as_str(),
            "affinity.exe"
                | "photo.exe"
                | "designer.exe"
                | "publisher.exe"
                | "affinityphoto.exe"
                | "affinitydesigner.exe"
                | "affinitypublisher.exe"
        ),
        _ => false,
    }
}
fn asset(root: &Path, name: &str) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    if name.is_empty() || name.contains([':', '\\']) {
        return Err("Choose a project asset.".into());
    }
    for part in Path::new(name).components() {
        if !matches!(part, Component::Normal(_)) {
            return Err("Invalid project path.".into());
        }
        path.push(part);
        if path.is_symlink() {
            return Err("Linked files cannot be launched.".into());
        }
    }
    if !path.is_file()
        || !path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err("Asset is no longer available.".into());
    }
    Ok(path)
}
fn tool_for(root: &Path, name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    let p = Path::new(&lower);
    if p.file_name()?.to_str()? == "project.godot" {
        return Some("Godot");
    }
    if p.ends_with("projectsettings/projectversion.txt") {
        return Some("Unity");
    }
    if p.file_name()?.to_str()? == "package.json" {
        let file = asset(root, name).ok()?;
        if file.metadata().ok()?.len() > 1024 * 1024 {
            return None;
        }
        let json: serde_json::Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        return ["dependencies", "devDependencies", "peerDependencies"]
            .iter()
            .any(|k| json[k]["three"].is_string())
            .then_some("Three.js");
    }
    match p.extension()?.to_str()? {
        "uproject" => Some("Unreal"),
        "blend" => Some("Blender"),
        "psd" | "psb" => Some("Photoshop"),
        "af" | "afdesign" | "afphoto" | "afpub" => Some("Affinity"),
        _ => None,
    }
}
fn supports(root: &Path, name: &str, tool: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    tool_for(root, name) == Some(tool)
        || match tool {
            "Affinity" => matches!(
                ext,
                "png" | "jpg" | "jpeg" | "tif" | "tiff" | "svg" | "psd" | "webp" | "pdf"
            ),
            "Photoshop" => matches!(
                ext,
                "png" | "jpg" | "jpeg" | "tif" | "tiff" | "exr" | "tga" | "webp"
            ),
            _ => false,
        }
}
fn arguments(tool: &str, path: &Path) -> Result<Vec<OsString>> {
    let folder = path.parent().ok_or("Missing project folder.")?;
    Ok(match tool {
        "Godot" => vec!["--editor".into(), "--path".into(), folder.into()],
        "Unity" => vec![
            "-projectPath".into(),
            folder.parent().ok_or("Missing Unity folder.")?.into(),
        ],
        "Three.js" => vec![folder.into()],
        "Blender" => vec!["--disable-autoexec".into(), path.into()],
        "Unreal" | "Affinity" | "Photoshop" => vec![path.into()],
        _ => return Err("Unknown editor.".into()),
    })
}
fn discover(root: &Path) -> Result<BTreeMap<String, Vec<String>>> {
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    for f in repo::scan(root)?.files {
        if f.status == "Deleted" || f.path.starts_with(".kalasetu/") {
            continue;
        }
        if let Some(tool) = tool_for(root, &f.path) {
            groups.entry(tool.into()).or_default().push(f.path)
        }
    }
    Ok(groups)
}
#[tauri::command]
pub async fn editor_targets(
    app: AppHandle,
    project: State<'_, Project>,
    expected: String,
) -> Result<Targets> {
    let apps = apps(&app)?;
    let projects = if expected.is_empty() {
        BTreeMap::new()
    } else {
        let root = project.current()?;
        if root != Path::new(&expected) {
            return Err("Project changed.".into());
        }
        worker(move || discover(&root)).await?
    };
    Ok(Targets { apps, projects })
}

#[tauri::command]
pub async fn choose_editor(app: AppHandle, tool: String, forget: bool) -> Result<Apps> {
    if !TOOLS.contains(&tool.as_str()) {
        return Err("Unknown editor.".into());
    }
    let mut list = apps(&app)?;
    if forget {
        list.remove(&tool);
    } else {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_title(format!("Select the installed {tool} application"))
            .add_filter("Application", &["exe"])
            .pick_file()
            .await
        else {
            return Ok(list);
        };
        if !valid_exe(&tool, file.path()) {
            return Err(format!("Choose the installed {tool} executable. For Three.js choose a supported code editor."));
        }
        list.insert(tool, file.path().into());
    }
    let path = config(&app)?;
    let dir = path.parent().ok_or("Missing settings folder.")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(tmp.as_file(), &list).map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(list)
}
#[tauri::command]
pub async fn launch_editor(
    app: AppHandle,
    project: State<'_, Project>,
    expected: String,
    tool: String,
    name: String,
    port: Option<u16>,
) -> Result<bool> {
    let _guard = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) || !TOOLS.contains(&tool.as_str()) {
        return Err("Project or editor changed.".into());
    }
    let target = asset(&root, &name)?;
    if !supports(&root, &name, &tool) {
        return Err("Choose a compatible file or project.".into());
    }
    let url = match port {
        Some(n) if tool == "Three.js" && n >= 1024 => Some(format!("http://127.0.0.1:{n}/")),
        Some(_) => return Err("Use a local preview port from 1024 to 65535.".into()),
        None => None,
    };
    let exe = apps(&app)?.remove(&tool);
    let description = if let Some(url) = &url {
        format!("Open {url} in the browser? This uses a server you started separately.")
    } else {
        let path = exe
            .as_ref()
            .filter(|p| valid_exe(&tool, p))
            .ok_or("Select the installed application first.")?;
        if path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
        {
            return Err("Use an editor installed outside this project.".into());
        }
        format!("Open {} with {}?\n\nOnly open projects you trust. An editor can run project code or change files.",target.display(),path.display())
    };
    if AsyncMessageDialog::new()
        .set_title(format!("KalaSetu · {tool}"))
        .set_description(description)
        .set_buttons(MessageButtons::YesNo)
        .show()
        .await
        != MessageDialogResult::Yes
    {
        return Ok(false);
    }
    if asset(&root, &name)? != target {
        return Err("Project changed.".into());
    }
    if let Some(url) = url {
        open::that_detached(url).map_err(|e| e.to_string())?;
    } else {
        let bin = exe.ok_or("Choose an editor.")?;
        let mut child = std::process::Command::new(&bin)
            .args(arguments(&tool, &target)?)
            .current_dir(bin.parent().ok_or("Missing editor folder.")?)
            .spawn()
            .map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_detection_and_safe_arguments() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        repo::workflow::tests::init(root);
        for (file, tool) in [
            ("Island A/project.godot", "Godot"),
            ("Scene.uproject", "Unreal"),
            ("Game/ProjectSettings/ProjectVersion.txt", "Unity"),
            ("Props.blend", "Blender"),
            ("Paint.afphoto", "Affinity"),
            ("Cover.psd", "Photoshop"),
            ("Web/package.json", "Three.js"),
        ] {
            let p = root.join(file);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, r#"{"dependencies":{"three":"0.1"}}"#).unwrap();
            assert_eq!(tool_for(root, file), Some(tool));
            assert!(supports(root, file, tool));
        }
        assert_eq!(discover(root).unwrap().len(), 7);
        let args = arguments("Godot", &root.join("Island A/project.godot")).unwrap();
        assert_eq!(args[2], root.join("Island A").as_os_str());
        assert_eq!(
            arguments(
                "Unity",
                &root.join("Game/ProjectSettings/ProjectVersion.txt")
            )
            .unwrap()[1],
            root.join("Game").as_os_str()
        );
        assert!(asset(root, "../outside.png").is_err());
        assert!(!supports(root, "commands.cmd", "Affinity"));
        fs::write(root.join("Web/package.json"), "{}").unwrap();
        assert!(tool_for(root, "Web/package.json").is_none());
    }
}
