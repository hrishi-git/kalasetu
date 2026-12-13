<p align="center">
  <img src="assets/tplusplus.png" width="280" alt="T Plus Plus Interactive">
</p>

<h1 align="center">KalaSetu · कलासेतु</h1>
<p align="center"><strong>Version control for artists, by TPlusPlus</strong></p>

KalaSetu brings together *kala* (art) and *setu* (bridge). We're building a desktop client that lets artists and developers work in the same Git project, each using tools they know.

**v0.1 · Windows read-only preview** — Open an existing Git project, review changes, search files, preview images and inspect the latest 80 commits. Publishing, cloning, updates and file reservations are planned. There is no installer yet.

## Try the preview

Run `kalasetu.exe` with Git for Windows on your PATH and the WebView2 runtime installed. Choose **Open project** (Ctrl+O) and select a trusted local working copy. A subfolder works too. The app refreshes when you return to it or press F5.

- **Changes** shows files Git reports as new, modified, renamed, deleted, added or in conflict.
- **Files** searches paths across tracked files and new files that Git has not ignored. PNG, JPEG, WebP, GIF and BMP files on disk have previews within resource limits.
- **History** searches recent version titles, authors and commit IDs. Select a version to see its changed paths.

## Build on Windows

Install Git, Node.js 24, Rust stable (MSVC), Visual Studio C++ build tools with a Windows SDK and WebView2. In PowerShell from the repository root, run

```powershell
npm.cmd ci
npm.cmd run check
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm.cmd run tauri build -- --no-bundle
```

The executable is in `src-tauri/target/release/kalasetu.exe`. For live development use `npm.cmd run tauri dev`. See [progress and limitations](PROGRESS.md).

## Where we're headed

Imagine opening a character model and seeing who has it reserved before you start editing. After you save, you can review the model and its textures together, describe your changes, and select **Share changes**. If the connection drops, you can see which version is safe on your computer and which one your teammates can download.

## Planned workflow

- Open a local project or join one hosted on Gitea or GitHub.
- Review changed artwork with thumbnails and reserve files for editing where supported.
- Share selected files, get updates and recover an earlier version as a copy.

We're starting with Windows, a Rust core, Tauri, Git and Git LFS. Standard Git remotes are part of the design. Shared reviews and live reservations may require an optional self-hosted service.

Read the [development plan](PLAN.md) for the proposed architecture, milestones and pilot tests.

## Help shape the workflow

[Open an issue](https://github.com/hrishi-git/kalasetu/issues/new) and tell us which creative tool you use, what you tried to share, and where you got stuck. Please leave out private artwork, credentials and internal repository URLs.
