<p align="center">
  <img src="assets/tplusplus.png" width="280" alt="T Plus Plus Interactive">
</p>

<h1 align="center">KalaSetu · कलासेतु</h1>
<p align="center"><strong>Version control for artists, by TPlusPlus</strong></p>

KalaSetu brings together *kala* (art) and *setu* (bridge). We're building a desktop client that lets artists and developers work in the same Git project, each using tools they know.

**v0.11.5 · Windows desktop preview** — Browse your projects, save offline, compare competing edits and share a version when you're ready. This build writes real Git commits and can publish to a remote. Try it on a test project first.

[Download KalaSetu for Windows x64](https://github.com/hrishi-git/kalasetu/releases/download/v0.11.5/KalaSetu_0.11.5_x64_en-US.msi) · [Release notes and SHA-256 checksum](https://github.com/hrishi-git/kalasetu/releases/tag/v0.11.5)

This preview MSI has no Windows publisher signature. Windows may show an unknown publisher warning. Download it directly from this repository and compare its SHA-256 with the release checksum. If you use 0.10.0, choose **Settings → Check for app updates**. Earlier versions need one manual installation.

Starting with 0.10.0, KalaSetu checks GitHub for app updates on startup. You can disable this or check manually in **Settings**. You decide when to install. KalaSetu checks the release address and verifies the download and version against the built-in public key before launching the installer.

## KalaSetu Studio

[Download the Docker Compose package](https://github.com/hrishi-git/kalasetu/releases/download/v0.11.5/KalaSetu-Studio_0.11.5_Docker.zip) and follow the included setup guide. The package includes the Rust service source and builds its image on your Docker host.

[Self-host Studio with Docker Compose](studio/README.md) to manage private Gitea projects with existing Gitea accounts. Studio is optional. The desktop client continues to work without a Studio server.

- **Artists** can open an HTTPS project, choose **Studio** and enter a one-time connection code from their studio website. The server checks the signed-in account's project permissions. Review previously enrolled copies from **Settings → Studio**.
- **Administrators** can see enrolled devices, set offline limits, block individual copies, offboard an artist and review audit events. Gitea team and repository permissions remain the authority for server access.
- **Cleanup** is a request to the enrolled device. It requires local confirmation and a clean checkout. Files go to the Windows Recycle Bin. Studio cannot erase backups or unmanaged clones, prevent direct filesystem access or enforce removal on an offline device.

## Get started

| If you have… | Choose |
| --- | --- |
| A folder on this computer | **Open project** or press Ctrl+O |
| An account and a project to find | **Workspaces → Join a project** |
| A project address | **Join from a link** or **Clone from URL** in Expert mode |
| Multiple teams or accounts to organize | **Workspaces** |

Choose **Pearl** for light glass, **Midnight** for navy and teal or **TPlusPlus** for charcoal, yellow and red. Open **Settings** on Home or in the project sidebar to change the theme, use Git terminology or turn on **Compact mode** for smaller thumbnails and tighter rows. KalaSetu remembers the selection on this computer. Windows controls native file pickers and credential prompts.

## Workspaces

Already on a team? Choose **Home → Workspaces → Join an existing workspace**. Give the team a name on this computer, choose Gitea or GitHub, then sign in with your existing account. For Gitea, enter your team's server address. Choose a project you have access to and download it. The workspace shortcut is saved locally before sign-in. If you cancel, use **Manage → Join a project** to continue.

Select a saved workspace from **Home → Workspaces** or the **Workspace** menu below **Home**. KalaSetu remembers the last project you opened in each workspace on this computer. If the folder is unavailable, choose another project. Use **Manage** to pick a different project, add a folder or edit the team's settings. **No workspace** means the current folder has no team shortcut.

Choose **New workspace** to organise local projects or configure another Git server. Add local projects from the recent list or another folder. Editing a server keeps your project and account shortcuts. Accounts on other servers stay inactive until you switch back.

Workspaces are local shortcuts. One project is open at a time. Switching keeps other accounts available. Unlinking a team account removes its saved workspace login. Project files and separate Git transfer credentials remain in place. The version-control selector currently offers Git. GitHub and Gitea are separate hosting options. Other Git servers can be used by clone address.

New HTTPS clones from a connected account use that account’s username for its host in the new checkout. Existing checkouts retain their Git settings. Git Credential Manager handles authentication. Workspace membership does not change commit authorship, access rights or SSH key selection.

## Recent projects

The welcome screen shows the last five projects you opened on this computer, newest first. Each shortcut shows its project name and folder. Search by project name or folder and hover for the full path. In a project, choose **Home** or press Ctrl+O to return to the welcome screen. Removing a shortcut leaves the project on disk.

## Asset library and review

Choose **Asset library** or right-click a file and select **Tags & review**. Use commas to enter tags and collection names. Search paths, tags and collections, or filter by collection, tag and review status. Open the same file again to change its metadata or post another comment. The newest entry for that path supplies its tags and collections.

- **Save privately** stores the entry under the checkout’s Git metadata. Other clones cannot see it. Anyone with access to the checkout can read it.
- **Add to project** creates a JSON record under `.kalasetu/reviews`. Check the tags, collections, decision, current comment and displayed Git name before adding it. Earlier private comments stay local. Save and upload the new record in Changes. Teammates can pull it and reopen the library. Check ignore rules if the record does not appear.
- Review decisions apply to the contents of a clean, saved file. Modified or staged files can receive private notes. An old approval will no longer appear as current when the asset changes. Tags and discussions follow the file path. Renaming a file starts a new discussion.
- These are team notes, not authenticated approvals or merge restrictions. The library reads up to 2,000 records across private and project folders. Shared notes are visible in the working tree, including before upload.

## Creative apps

Choose **Creative apps** in the project sidebar, in Settings, or by right-clicking an asset. Select **Choose app** and pick an installed Windows executable for that tool. Choices stay on this computer. Review the editor and project path in the native confirmation. Only open trusted projects. Editors can run plugins and scripts or modify files. KalaSetu does not install engines, run builds or start development servers.

| Application | Supported workflow |
| --- | --- |
| Godot | Detect project.godot, including nested projects. Launch the selected Godot editor with the project folder. |
| Affinity | Open .af, .afphoto, .afdesign, .afpub and compatible images with the chosen Affinity application. Change the executable to switch between older standalone apps. |
| Three.js | Detect a three dependency in package.json. Open the package folder in VS Code, Cursor, VSCodium, WebStorm or Zed. Open a separately running HTTP preview on 127.0.0.1 using the chosen port. |
| Unity | Detect ProjectSettings/ProjectVersion.txt and launch the project in the selected Unity editor. |
| Unreal | Open a .uproject in UnrealEditor or UE4Editor. |
| Blender | Open .blend files with automatic script execution disabled. |
| Photoshop | Open PSD, PSB or supported image files in Photoshop. |

The file picker expects a desktop executable. Store aliases and custom executable names may be unsupported. Application launching does not provide native previews for proprietary scene and document formats. During save or upload selection, use **Include metadata** to add changed Godot .uid or Unity .meta companions of selected files. Review the final selection before saving.

## File history and comparison

In **Files**, **Changes** or **Favorites**, right-click a file and choose **File history**. The list follows Git-detected renames through up to 100 versions and tries thumbnails for the first 12 available image revisions. LFS assets load on selection to avoid bulk downloads. Select a version and compare it with your working file or another saved version. Use **Slider**, **Side by side** or **Difference**. Difference compares rendered previews on a dark background. Black means matching display pixels. This view is intended for visual review, not precise color measurement.

Use **Save a copy** for a separate file. **Restore version** asks for confirmation, backs up an existing working file, and restores the selected contents as a local edit. The index and published history stay intact. Staged work, conflicts and changes during review can block replacement. Use **Backups** to export previous edits. Opening the timeline selects the newest available version. Loading large files can require server access.

Right-click to pin a file or folder to **Favorites** on this computer. Pinned folders include subfolders. Ctrl+1 through Ctrl+4 select Changes, Files, History and Favorites. Ctrl+F focuses search and Ctrl+H opens the selected file’s history.

## Team activity and workspace policies

**Team activity** lists the latest 40 commits on the current branch’s last known server reference. Select a version for its changed files, or choose **Check for updates** to refresh. The author and date come from Git. Server audit events and the identity of the person who pushed are unavailable.

In **Settings**, enable background checks to refresh the open project every 90 seconds while idle. This works while the window is minimized. Network checks can request sign-in. Enable **Windows notifications** separately for team updates, reservations and transfers. Both options default to off. Windows controls alert delivery.

In **Home → Workspaces → Edit**, set file extensions and a size threshold from 1 to 4096 MiB. These preferences apply to projects in that workspace. They suggest large file storage and extend the formats eligible for automatic reservations. Team tracking rules and per-project automatic reservations still need confirmation. Check team reservations in the **Auto-lock** dialog to see the owners reported by the server.

## Activity and logs

The project console shows important events. Choose **Verbose** to include background work and previews. Drag the handle above Activity or focus it and press the arrow keys to resize. Click **Activity** to collapse it. The console keeps up to 400 events in memory for this session.

**Settings → Save log** starts off. Choose an unused .log filename outside your projects to record subsequent actions with UTC timestamps. Logging includes both detail levels until you stop recording or exit. It records operation names and outcomes, without capturing typed text, file contents, URLs, paths or raw Git errors. A completed operation may still return a warning in the app.

## Workspace toolbar

**Pull updates** brings in reviewed changes from your team. **Upload changes** checks the team branch before review and again before publishing. If the team has newer work, review and pull it first. If both sides have new versions, use **Compare versions** to combine the work, then review the upload again. Both stay in the top toolbar on Changes, Files and History. Use **Check for updates** to refresh counts without changing local files. **2 local versions to upload** means two commits are saved on this computer and waiting to be sent. **1 team version to download** means the server has work you can pull. **Last known** identifies cached information. Unsaved changes have their own count in the sidebar.

Hover over a command to see its Git term. Turn on **Expert mode** in Settings to use Git labels directly. KalaSetu remembers this choice on this computer. Both modes have the same review steps.

| Standard | Expert |
| --- | --- |
| Save version | Commit |
| Upload changes | Push |
| Pull updates | Pull |
| Check for updates | Fetch |
| Join project | Clone |
| Undo edits or Undo deletion | Discard changes |
| Compare versions | Merge |

## Browse files

Use the list or grid buttons above the files in Changes, Files, History, upload selection, file reviews, reservations and Backups. Files are grouped by folder. Pick a file extension or sort within each folder by name, size or time. Use the arrow to reverse the order. Final reviews keep the complete path list available without a type filter.

The file icon and label show its Git status. **Tracked** means the working file matches the saved copy. **Untracked** means a new file is outside Git until you save it. The detail pane shows the path, file type, size, last modification time and branch. History shows the commit time and stored Git blob size, which can be a pointer for LFS files. A dash means metadata is unavailable.

## Branches

1. Save or move outstanding changes. Click the branch name or **Branches** in the sidebar.
2. Enter a name such as `art/lighting`, choose **New branch** and confirm. Save your experiments on that branch.
3. To finish, switch to the receiving branch, for example `main`. Find your work branch and choose **Merge into main**. Review the direction before combining locally. Upload separately when ready.
4. **End branch** removes a local branch only after its work is included in the current branch and Git allows deletion. Server branches stay intact.

The branch panel manages local branches. A conflicting local merge stops before modifying the working copy. Resolve it in Git. Diverged copies of the same server branch still use **Compare versions**.

## Undo local changes

Right-click a file in **Changes** or **Files**, or use its three-dot menu. Choose **Undo edits** or **Undo deletion**. In Changes you can also check files and choose **Undo selected edits**, or use **Undo all edits** across all pages and filters. Review the exact paths before confirming. Counts include eligible files only. Undo restores tracked, unstaged edits and deletions from the latest local version. Staged, partially staged and new files stay untouched. This does not undo a commit or change the server.

KalaSetu verifies a backup of every replaced edit before restoring the batch. Use **Backups** to recover an edit under a new name. Keep enough free space for local copies and avoid editing during restore.

## Upload all changes

Choose **Upload changes → Select all**. The count includes changes across every page, even deletions and files outside the current search. Ignored untracked files stay excluded. Uncheck anything you want to leave out.

Describe the changes, choose **Review files**, then **Save and review upload**. This creates a local version. Check the destination and all pending versions before clicking **Upload changes**. Canceling at the last screen leaves the local version intact. Earlier commits travel together with the new one, even if you uncheck a file that was already committed.

## Try the preview

Install the Windows MSI or run `kalasetu.exe`. You'll need Git for Windows on your PATH and the WebView2 runtime. Include Git Credential Manager for account browsing and Git LFS for large files and reservations.

Choose **Open project** (Ctrl+O) or drop a trusted project folder onto the window. A subfolder works too. The app refreshes when you return to it or press F5.

To find a project online, choose **Workspaces → Join a project**. For GitHub, use your existing sign-in or **Sign in again** in a browser. For Gitea, enter your existing email or username and click **Sign in**. Enter your password in the native Windows prompt. No separate KalaSetu account is required. Select a project and choose an empty folder.

**Remember me in this workspace** stores the verified username and protects the secret in Windows Credential Manager under a key specific to the workspace, HTTPS server and Gitea account. KalaSetu also provides the verified credential to Git Credential Manager for HTTPS transfers when possible. Other Git clients can use those transfer credentials. Clear the checkbox to avoid saving a new sign-in. Git may prompt for transfers separately. Use the unlink button under Team accounts to forget an existing workspace sign-in.

Password sign-in requires a verified Gitea email and a server that permits Basic authentication. Use **Advanced sign-in** for an authenticator code or a Gitea access token when required. Security-key accounts and two-factor Git transfers may need a token with appropriate profile and repository access. The app never stores one-time codes.

### Find and protect artwork

- **Changes** shows files Git reports as new, modified, renamed, deleted, added or in conflict.
- **Files** searches paths across tracked files and new files that Git has not ignored. Previews support PNG, JPEG, WebP, GIF, BMP, TIFF, TGA, EXR, HDR, SVG and flattened 8-bit RGB PSD composites with raw or RLE compression. SVG rendering omits text and linked or embedded images. HDR and EXR previews convert to standard display values. The file limit is 64 MiB, or 2 MiB for SVG. A memory cache keeps up to 160 thumbnails, capped at 24 MiB.
- **History** searches recent version titles, authors and commit IDs. Select a version to see its changed paths.
- **Restore copy** saves a historical file under a new name. For deleted files, choose an earlier version containing the file.
- **Check availability** queries the Git LFS server from a file preview. Reserve before editing and release after sharing. This requires a host with LFS locking support. Clients can ignore advisory locks.
- **Auto-lock** is optional per checkout. KalaSetu requests reservations when it detects edits to supported tracked assets. Someone else may already be editing a file by then. After a verified share, it can release reservations it made if there are no newer edits. Manual reservations stay in place.
- **Refresh** checks for changes on demand. The app also checks for changes every 12 seconds while visible.
- **Grid** and **List** switch the asset layout. Transfer percentages appear when Git reports them. Retry rechecks the project before another upload.

## Work with a team

1. **Home → Join from a link** accepts a trusted GitHub, Gitea or other Git clone address over HTTPS or SSH. Choose an empty destination folder. Set up your Git credentials or SSH key beforehand. Keep passwords and tokens out of the URL.
2. Saves automatically check existing large-file rules. By default, for PSD, BLEND, FBX, EXR, UASSET, UMAP and files of 50 MiB or more outside these rules, choose **Review LFS rules** or **Save without LFS**. Confirming the proposed file types returns you to the save review with the new rules selected. File names without a simple extension may need a custom rule. **Settings → Large file rules** configures common art formats for this checkout after review. Install Git LFS first and check that your host supports it. Save the resulting `.gitattributes` to share the rules with teammates.
3. In **Changes**, check the files you want, choose **Save version**, describe the change and review the list. Confirm to create a local commit. Your Git name and email must be configured.
4. **Upload changes** lists the destination and every saved version pending on this branch. Earlier local commits go too. After confirmation, KalaSetu pushes to the same branch name on `origin` and checks the remote tip.
5. **Check for updates** refreshes the incoming and outgoing counts from the server. Until then, counts can reflect the last check. **Pull updates** previews incoming versions. Save or move local changes first.
6. If both sides have saved changes, choose **Compare versions**. For each competing edit, preview or export copies, then choose **Use my file** or **Use team file**. Each choice keeps the entire file. **Combine locally** creates a version with both histories. Review it before sharing. Complex conflicts may require help in Git.

**Working offline?** Save versions locally and share when connected. After an interrupted share, reopen the project and check sync. KalaSetu checks whether the server received the version. If it's still outgoing, review and share again. Uploads never restart on their own.

## Build on Windows

Install Git, Node.js 24, Rust stable (MSVC), Visual Studio C++ build tools with a Windows SDK and WebView2. In PowerShell from the repository root, run

```powershell
npm.cmd ci
npm.cmd run check
node --test tests/files.test.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm.cmd run tauri build -- --no-bundle
npm.cmd run tauri build -- --bundles msi
```

The executable is in `src-tauri/target/release/kalasetu.exe` and the unsigned installer is in `src-tauri/target/release/bundle/msi/`. Packaging requires WiX tools, which Tauri can download. For live development use `npm.cmd run tauri dev`. See [progress and limitations](PROGRESS.md) for optional integration tests.

## Where we're headed

Release maintainers can run `./scripts/Sign-Release.ps1` in PowerShell 7 after an MSI build on the signing machine. It uses the Windows user’s DPAPI-protected key outside the checkout, creates a detached signature, manifest and checksum, then tests the package and a modified copy. Publish all four files together on the matching GitHub release. Keep a protected recovery copy of the signing key separate from the repository.

Live review notifications, more preview formats and further testing with studio teams are planned.

Read the [development plan](PLAN.md) for the proposed architecture, milestones and pilot tests.

## Help shape the workflow

[Open an issue](https://github.com/hrishi-git/kalasetu/issues/new) and tell us which creative tool you use, what you tried to share, and where you got stuck. Please leave out private artwork, credentials and internal repository URLs.
