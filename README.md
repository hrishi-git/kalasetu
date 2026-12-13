<p align="center">
  <img src="assets/tplusplus.png" width="280" alt="T Plus Plus Interactive">
</p>

<h1 align="center">KalaSetu · कलासेतु</h1>
<p align="center"><strong>Version control for artists, by TPlusPlus</strong></p>

KalaSetu brings together *kala* (art) and *setu* (bridge). We're building a desktop client that lets artists and developers work in the same Git project, each using tools they know.

**v0.3 · Windows desktop preview** — Join a project, preview assets, reserve files, save local versions and share changes. This build writes real Git commits and can publish to a remote. Try it on a test project first.

## Share all changes

Choose **Share → Select all**. The count includes changes across every page, even deletions and files outside the current search. Ignored untracked files stay excluded. Uncheck anything you want to leave out.

Describe the changes, choose **Review files**, then **Save and review sharing**. This creates a local version. Check the destination and all pending versions before clicking **Share**. Canceling at the last screen leaves the local version intact. Earlier commits travel together with the new one, even if you uncheck a file that was already committed.

## Try the preview

Run `kalasetu.exe` with Git for Windows on your PATH and the WebView2 runtime installed. Choose **Open project** (Ctrl+O) and select a trusted local working copy. A subfolder works too. The app refreshes when you return to it or press F5.

- **Changes** shows files Git reports as new, modified, renamed, deleted, added or in conflict.
- **Files** searches paths across tracked files and new files that Git has not ignored. PNG, JPEG, WebP, GIF and BMP files on disk have previews within resource limits.
- **History** searches recent version titles, authors and commit IDs. Select a version to see its changed paths.
- **Restore copy** saves a historical file under a new name. For deleted files, choose an earlier version containing the file.
- **Check availability** queries the Git LFS server from a file preview. Reserve before editing and release after sharing. This requires a host with LFS locking support. Clients can ignore advisory locks.
- **Recent projects** stores six folder shortcuts locally. Removing a shortcut leaves the project intact. The app checks for changes every 12 seconds while visible.
- **Grid** and **List** switch the asset layout. Transfer percentages appear when Git reports them. Retry rechecks the project before another upload.

## Work with a team

1. **Join project** accepts a trusted GitHub, Gitea or other Git clone address over HTTPS or SSH. Choose an empty destination folder. Set up your Git credentials or SSH key beforehand. Keep passwords and tokens out of the URL.
2. **Enable large files** configures Git LFS for this checkout after review. Install Git LFS first and check that your host supports it. Save the resulting `.gitattributes` to share the rules with teammates.
3. In **Changes**, check the files you want, choose **Save version**, describe the change and review the list. Confirm to create a local commit. Your Git name and email must be configured.
4. **Share** lists the destination and every saved version pending on this branch. Earlier local commits go too. After confirmation, KalaSetu pushes to the same branch name on `origin` and checks the remote tip.
5. **Get updates** previews incoming versions. Save or move local changes first. If the histories diverge, resolve the merge in Git before continuing.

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

Shared reviews, automatic recovery after interrupted transfers and more preview formats are planned.

Read the [development plan](PLAN.md) for the proposed architecture, milestones and pilot tests.

## Help shape the workflow

[Open an issue](https://github.com/hrishi-git/kalasetu/issues/new) and tell us which creative tool you use, what you tried to share, and where you got stuck. Please leave out private artwork, credentials and internal repository URLs.
