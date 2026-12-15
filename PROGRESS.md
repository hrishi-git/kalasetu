# KalaSetu progress

## Workspace list · unreleased

Saved workspaces open directly from the list. New workspace covers provider sign-in and local folders. Edge simulations verified project resume after switching and reload, missing folders, Gitea sign-in entry and local setup. Next check the same flow with a real team login on Windows.

## Join and resume workspaces · unreleased

Workspaces now separates joining a team with its Git provider from creating a local workspace. Selecting a saved team restores its last successfully opened project. Manage opens its projects and settings. The workspace list and last selection are local to this computer.

Svelte checks, six file tests and 36 Rust tests passed. Five optional tests were skipped. Simulated Edge tests covered Gitea and GitHub sign-in entry, shared projects, resuming after reload and missing folders. Next test a real team account with two authorised projects and restart the desktop app before switching back.

## Workspace switcher · unreleased

The project sidebar shows the current workspace under Home. Shared projects can change workspace in place. Choosing another team opens its project list without reassigning the open folder. Unassigned projects show No workspace.

Windows checks covered Svelte, six file tests, 36 Rust tests and a simulated Edge run for shared, separate and unassigned projects. Five optional Rust tests were skipped. Next, try a shared test folder in two real workspaces with different large-file settings, switch in the sidebar and verify the active team's suggestions.

## 2026-12-15 · v0.11.5 Studio preview

- 0.11.0–0.11.2 introduced permission-aware discovery, a self-hosted Rust and SQLite service, Gitea OAuth with PKCE, an administrator dashboard and single-use enrollment codes for private HTTPS projects.
- 0.11.3–0.11.5 added configurable offline leases, read-only publishing controls, offboarding and cleanup requests, local recovery checks and audited device acknowledgments.
- Passed Windows frontend checks, 6 Node tests, 36 default Rust tests and 2 optional integration tests. Passed 2 Studio loopback tests on Windows and Linux. The [Linux Compose run](https://github.com/hrishi-git/kalasetu/actions/runs/49468015519) built the image, started the service, checked the sign-in page and database, restarted the service and ran the API tests.
- Limitations — Studio manages enrolled copies through KalaSetu. Files are unencrypted and usable with other tools. Cleanup requires local confirmation, checks local origin refs and moves a verified folder to the Recycle Bin. The device reports the outcome. Administrators must revoke repository access separately in Gitea.
- Next manual test — deploy behind HTTPS using [the setup guide](studio/README.md). Use a disposable private repository, a reader and a writer. Check role changes, offline expiry and offboarding with a disconnected device. Preserve unpublished work, decline cleanup, retry and confirm recycling on a clean disposable clone. Verify the dashboard after restart. Live user authentication, an actual Recycle Bin move and upgrading from 0.10.0 on a clean PC remain unverified.

## 2026-12-15 · v0.10.0 Windows preview

- Added automatic startup checks and manual app updates in Settings. The Windows x64 updater restricts the release URL, requires a signed version and verifies the MSI before installation. The initial MSI has no Windows publisher signature.
- Large projects use up to four metadata workers. Background refreshes still scan Git and disk but skip sending an unchanged snapshot to the UI.
- Passed npm ci, Svelte checks, 6 Node tests including 100,000 simulated frames, 34 default Rust tests including a temporary 2,050-file project, two optional integration tests and both Windows builds. The release verification test accepted the signed MSI, checked its version and rejected a one-byte mutation.
- Next manual check — install on a clean Windows x64 VM with Git for Windows and WebView2. Check for app updates in Settings, then test a full upgrade when the next signed release exists. Studio-scale network storage performance and live authenticated Gitea transfers remain unverified.

## 2026-12-15 · v0.9.1 workspace sign-in

- Added Gitea email and username sign-in using Windows prompts and HTTPS. The authenticated profile resolves the canonical username. Primary and verified secondary addresses are checked. Passwords and tokens stay in the native layer. Workspace preference keys include the workspace, server and verified username. Advanced sign-in offers a code prompt and token fallback.
- Passed the frontend check and 32 default Rust tests, including a loopback Basic-authentication and OTP fixture and a disposable Windows Credential Manager round-trip. No personal credentials were used.
- Next manual check — sign in with a disposable account on a server with password access enabled. Restart, verify the correct workspace account, then unlink it. A second workspace on the same host should retain its own login. Git transfer credentials are managed separately.

## 2026-12-15 · v0.9.0 Windows preview

- Creative apps detects nested Godot, Unity, Unreal and Three.js projects and Blender, Photoshop and Affinity documents. The native picker saves installed executable choices outside projects. A confirmation shows the target before opening. Three.js supports a separate local preview server. No project script is run by KalaSetu.
- Save and upload selection offer related changed .meta and .uid files. Both normal and compact file details use small, separate history and favorite icons.
- Built the standalone executable and unsigned MSI. Frontend checks passed without warnings, five Node and 30 default Rust tests passed, and the public clone and loopback reservation tests passed. Inspected the Windows review form, application picker, pin state and both density settings in a disposable checkout.
- Detection and argument tests used fixture files for all seven tools. External editor launches, Store aliases, authenticated servers and opening a live Three.js development server remain unverified. These integrations are launchers, not extensions embedded in the editors.
- Next manual check — open a trusted disposable project containing a nested project.godot, a Three.js package and an Affinity document. Select installed editors and confirm each intended path. Check that declining a launch leaves the project unchanged. Start a trusted local preview separately, choose its port and verify the browser address.

## 2026-12-15 · v0.8.0 asset library

- The preceding 0.7.5 patch placed history and pin controls beside the filename. Both densities keep distinct keyboard-focusable targets and root files show their name once. The Windows executable and MSI built after four Node and 28 Rust tests.
- Added tags, collections, comments, review status and filters. Local records live under the checkout’s Git metadata. Optional project records use separate JSON files for normal review, save and upload. Content IDs prevent old approvals appearing on modified files. Review names come from Git configuration and are not authenticated signatures.
- The frontend check and 29 default Rust tests passed. Next test — add a private note in a disposable checkout, then add a separate project review. Inspect the JSON before saving, check a second clone after upload, and edit the asset to verify status changes.

## 2026-12-15 · v0.7.4 Windows preview

One cumulative build covers the 0.7 milestones.

- **0.7.0** added per-file history following Git-detected renames, version thumbnails, slider, side-by-side and difference comparisons. Restore checks the current version and content hash, rejects staged work and protects existing edits with a backup. Saving a separate copy remains available.
- **0.7.1** added TGA, TIFF, HDR, EXR, SVG and flattened RGB PSD previews. Serialized decodes and a bounded in-memory cache limit memory use. Bulk history thumbnails skip LFS downloads. Selecting a version can fetch its original.
- **0.7.2** added the team branch feed, opt-in background server checks and optional native notifications. Team activity uses commit author and date, not a server audit log.
- **0.7.3** added workspace-specific extensions and size thresholds, expanded automatic reservation eligibility and added reservation owners. Project-level automatic locking remains opt-in.
- **0.7.4** added file and folder favorites, keyboard navigation, search and history shortcuts, and a read-only history interface for future version control providers. Git remains the only implementation.

The frontend check passed without diagnostics. Four Node and 28 default Rust tests passed, as did the public clone and loopback reservation integrations. Windows checks with a disposable project covered thumbnails, all three comparisons, team file details, pinning and unpinning. The two authenticated account tests were skipped. Windows notification delivery is unverified.

Limits include 100 file versions, 12 thumbnail candidates, 40 team versions, 64 MiB preview inputs and 2 MiB SVGs. Differences use rendered previews. PSD support requires an 8-bit RGB composite with raw or RLE compression. SVG previews skip linked and embedded images and text. The preview cache uses path, size and modification time. Restart if an external tool replaced a file without changing these attributes.

Next reproducible test — install on two Windows workstations with disposable clones of the same server project. Enable background checks and notifications on one. Upload on the other, verify one alert and inspect Team activity before pulling. Enable automatic reservations on a supported server and verify the other artist sees the owner. Confirm the working file stays unchanged until an explicit pull or restore.

## 2026-12-15 · v0.6.1 Windows preview

- Added the panoramic bridge painting to Home alongside the recent-project list. The image stays visible with five recent projects.
- Upload review checks the fetched branch tip against the advertised version, checks ancestry and revalidates before push. A behind branch offers a reviewed pull. Divergent versions require comparison. Upload never silently merges or overwrites the working tree.
- Uncovered common art formats and files of at least 50 MiB prompt for Git LFS before commit. The optional setup reviews extension rules and resumes the original save review with .gitattributes included. Custom rules may be needed for unusual names or nested overrides.
- Passed the frontend check, three Node tests and 25 default Rust tests including the behind-branch check and small uppercase PSD setup and commit. Four optional tests skipped.
- Next manual check — in two disposable clones, publish a change from one after opening the upload review on the other. Confirm the stale upload stops. Then review an untracked PSD in the second clone, enable its rule and verify the description and selections before committing.

## 2026-12-15 · v0.6.0 Windows preview

- Home now holds project opening, joining, recent projects and workspaces. Each workspace can save its own Git hosting provider and HTTPS server. Older workspace files remain readable. Git is the only available engine. Other Git hosts use a clone link.
- Settings groups themes, Expert mode, Compact mode and console preferences. Check for updates refreshes server information. The local scan time is separate. Project saves check file attributes automatically. The 50 MiB warning is advisory. New tracking rules still require review and Git LFS must be installed for tracked assets.
- The bottom console resizes and collapses. Optional session logging writes operation names, outcomes and selected UI actions to a new file. Logs omit arguments, typed values and raw errors. They are diagnostic summaries, not a complete audit trail.
- Passed the frontend check, three Node tests, 24 default Rust tests, public clone and loopback reservation tests. Verified Home, configured Gitea sign-in form, Settings, compact rows, verbose console and the default-off log dialog on Windows with a disposable project. Authenticated server tests were skipped.
- Next manual test on Windows — create two disposable workspaces with different servers. Restart and verify each account form. Choose a fresh .log file, drag the console handle, switch detail levels, stop recording and confirm later navigation adds no lines. Verify timestamps and absence of private values.

## 2026-12-15 · v0.5.1 Windows preview

- Replaced the mixed welcome actions with four matching icon buttons, a searchable recent-project panel and a drag-and-drop hint. Pearl is the default. Midnight and TPlusPlus use dark surfaces. The theme picker in the welcome header and project sidebar remembers the selection locally.
- Shared glass styling, named dialog headings, icons, close controls, form fields and button styles now cover the in-app dialogs. Windows still draws its own file pickers and credential prompts.
- Passed the frontend check, three Node tests and 21 default Rust tests. Built the standalone executable and unsigned MSI. Checked all three welcome themes, theme persistence after restart, workspace creation form, clone dialog, Escape dismissal and branch dialog on Windows. A disposable project exposed an old dark background behind Pearl file rows. Removed it and checked the corrected release executable.
- Next manual test at high display scaling: open five disposable projects, restart, search by folder name and verify keyboard navigation through the theme selector and recent projects. Check the project review and conflict dialogs in all themes. Clean-machine installation is still unverified.

## 2026-12-14 · v0.5.0 Windows preview

- Named local workspaces group project paths and multiple GitHub or Gitea account shortcuts. The version-control selector separates Git from hosting providers. New account-based HTTPS clones set a host-specific username in the new checkout. Existing repository settings stay intact.
- The sidebar shows the active project and branch. Less frequent settings live under Project tools. The sync strip describes local versions waiting to upload and team versions ready to download. Cached counts are labeled.
- Shared file views group by folder and offer list and grid layouts, extension filters and sorting by name, size and time. File details include status icons, staged state, branch and local timestamps. Right-click and the three-dot menu open the reviewed undo workflow. Final review lists omit the type filter so every affected file remains available.
- Branches offers local creation, switching, merge direction, inclusion status and guarded deletion. The working tree must be clean. A divergent local merge uses Git merge-tree and commit-tree before a fast-forward. As with the earlier local combination workflow, standard commit hooks do not run on the generated merge commit. Use a current Git for Windows. Local branch conflicts require Git assistance. Branch deletion never removes server refs.

### Verification and limits

Passed the frontend check, 21 default Rust tests, three Node file-browser tests, a public GitHub clone and the loopback Git LFS reservation test. Tests cover workspace separation and serialization, same-host username selection, metadata, clean branch merges, refused deletion before merge, preservation of untracked work and conflicting branches. Desktop checks with a disposable checkout covered the workspace entry point, file details, filtering to two text files, grid thumbnails, right-click undo choices, branch safeguards, transfer wording and history file controls.

One checkout is active at a time. Workspace shortcuts are local to this computer. Credentials remain with Git Credential Manager. Git is the only version-control engine implemented. Live signed-in provider combinations and the installer on a clean machine remain unverified. Measure metadata refresh on production-sized projects before rollout.

### Next reproducible test

With two disposable accounts and test repositories, create two company workspaces. Connect GitHub and Gitea in one, link a different account in the other and join a project from each. Restart and verify both project lists, account selection and independent upload destinations. In a clean checkout create a branch, save a small image, switch back, merge and end the branch. Confirm the server is unchanged until Upload changes.

## 2026-12-13 · v0.4.2 Windows preview

- Standard mode uses Upload changes, Undo edits and Undo deletion. Expert mode uses Push and Discard changes. The review, backup and upload safeguards remain in place.
- The welcome screen and sidebar switcher show up to five recent local folders, newest first. Opening a folder again moves it to the top. The switcher marks the current project and offers a folder picker.
- Passed the frontend check and all 18 default Rust tests. Built the Windows executable and unsigned MSI. Verified the welcome screen, reopening a disposable project, current-project marker and both sets of labels in the desktop app. The desktop profile had one recent shortcut. Automated coverage checks ordering, promotion and the five-item limit with older six-item data.
- Next manual test on a clean Windows profile: open six disposable checkouts including two with the same folder name. Restart, check that only the latest five appear with distinct paths and switch to the fifth. Verify it moves to the top and removing another shortcut leaves its folder untouched.

## 2026-12-13 · v0.4.1 Windows preview

- Pull updates and Sync to server are always in the project toolbar. Grid and List sit beside the file count in Files. The sidebar Expert mode switch remembers the preferred vocabulary locally. Standard controls have Git tooltips.
- Revert file, Revert selected and Revert all use an explicit path review. Rust verifies recovery copies and checks the full batch again before one literal-path worktree restore. Deleted tracked files can be brought back. Revert all spans searches and pages. New, staged and partially staged files stay untouched.
- Passed the frontend check and 17 default Rust tests, including 65-file recovery, stale review rejection, literal names and preservation of unrelated and partially staged edits. Built the x64 executable and unsigned MSI. In the desktop app, checked both label modes, the file layout switch, single-file control and mixed-selection review. Selecting one modified file and one new file showed two files to save and one to revert. Canceled the review. Automated tests exercise the actual restore.

### Limits and next reproducible test

Revert operates on regular files in a working copy. A Git or disk failure during restore can leave a partial result. Check Changes and Backups before retrying. Revert does not undo published history. Next, in a disposable checkout with a tracked image and a deleted tracked file, edit the image, filter it out, choose Revert all and verify both paths appear. Confirm, then export the image from Backups under a new name and compare the bytes to the edit.

## 2026-12-13 · v0.4 Windows preview

- Added GitHub and Gitea project browsing with Git Credential Manager, local account shortcuts and folder drop support. Users enter replacement Gitea tokens in a Windows prompt.
- Check sync shows incoming and outgoing versions. Interrupted shares leave a local record so the next check can verify whether the server received the version. A new upload requires review.
- Auto-lock requests Git LFS reservations for supported modified assets and tracks which ones KalaSetu may release after a verified share. Discard with backup protects eligible unstaged edits and offers recovery as a separate file.
- Compare versions uses a temporary index for clean, diverging branches. Artists can preview images or limited text, export either side and choose whole files before combining locally. Both parents remain in history.

### Windows checks

Passed the frontend check, 15 default Rust tests and three opt-in checks covering a public clone, authenticated GitHub listing and a loopback LFS server. Built the standalone executable and x64 MSI. Administrative extraction produced the same executable except for the three-byte Tauri bundle marker. Installation and uninstall still need a clean Windows test.

In a temporary two-copy desktop test, choosing the team image produced a two-parent version with the expected image bytes. The remote stayed unchanged. After reopening, sync showed zero incoming and two outgoing versions. The empty Backups screen was checked in the desktop app. Automated tests cover discard and recovery, interrupted sharing and lock ownership.

Run the README checks first. With a saved GitHub sign-in, set `KALASETU_TEST_LOGIN` to the GitHub username and run the following in PowerShell.

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored --skip gitea_listing
```

For the separate read-only Gitea check, set `KALASETU_GITEA_URL` and `KALASETU_GITEA_LOGIN` to the HTTPS server and username after connecting in the app. Run `cargo test --locked --manifest-path src-tauri/Cargo.toml gitea_listing -- --ignored`. Keep credentials in Git Credential Manager.

### Limits and next reproducible test

The live Gitea version endpoint responded, but the saved sign-in returned HTTP 401. Authenticated Gitea browsing and live two-user locks remain unverified. Use a disposable LFS-enabled project and two test accounts. Connect with fresh credentials, join in separate folders, enable Auto-lock in one, edit a tracked PSD and verify the second account sees the reservation. Save offline, reconnect, share and verify the second account can reserve the file. Repeat with a manual reservation and confirm it stays held.

Auto-lock detects edits after they happen. Retry checks the server before a new upload and does not resume individual bytes. Renames, delete/edit conflicts, special file modes and existing merges may require Git. The local merge uses Git commit-tree, so ordinary commit hooks do not run for it. Backups consume local space. Folder drop, replacement credentials and conflict export still need hands-on testing. Builds are unsigned.

## 2026-12-13 · v0.3 Windows preview

- Share and Changes select all changed paths across pagination and filters. Share offers a local save followed by a separate review of all pending commits.
- Added a recent folder list, gallery, visible-window polling, Git transfer progress, manual retry, verified Git LFS reservations and restore-as-copy for regular and LFS blobs.
- Windows desktop smoke test selected and pushed all 70 changes plus an earlier commit to a temporary bare remote. The ignored file stayed out. Verified automatic detection of an additional file.
- All 14 tests passed with Git LFS installed and opted-in tests enabled. Run `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored` to include a public GitHub clone and a local loopback LFS lock server. Coverage includes 126 changes across three pages, deletions, binary restore and refusing to overwrite an existing copy.

### Limits and next steps

Reservations are manually checked and released. Test with two accounts on live Gitea and GitHub projects before studio rollout. Git reports progress per phase. Retry starts a fresh check, with no automatic resume, cancellation or restart journal yet. Benchmark polling and preview performance on large projects. The executable is unsigned.

## 2026-12-13 · v0.2 Windows preview

- Save selected files after reviewing a temporary Git index. Recheck the branch, paths and resulting tree when the user confirms. Block partial staging, unselected staged files and active Git operations.
- Share by explicit commit ID to the current branch on origin. Review all outgoing versions and verify the remote tip. Preview incoming commits and only fast-forward clean projects.
- Join trusted HTTPS and SSH repositories in empty folders using the existing Git installation. Offer opt-in Git LFS setup for PSD, Blender, FBX, EXR and Unreal assets.
- Passed 11 Rust tests including a public GitHub HTTPS clone, an isolated two-checkout round trip, a rejected push, stale review checks, staged rename and deletion, and a real LFS pointer. The public clone is opt-in via `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored`. The LFS check requires Git LFS installed.
- Tested the packaged Windows UI by selecting and committing one PNG out of three changes. The other two stayed in Changes.

### Limits of v0.2

Only use trusted projects. Git runs configured filters and hooks. A failed commit can leave files staged. Avoid concurrent edits or Git operations while confirming. The preview uses existing Git authentication, with no account picker, transfer cancellation, automatic merge or recovery journal. Remote review fetches objects before confirmation. Live Gitea, private authentication, SSH and hosted LFS transfers still need verification. Git LFS setup changes local hooks and tracking rules after confirmation and does not migrate past versions. There is no installer or code signing yet.

### Follow-up from v0.2

1. Test two accounts on disposable Gitea and GitHub repositories including hosted LFS, interrupted uploads, protected branches and expired credentials.
2. Add transfer progress, retry and restart recovery. Confirm branch reachability before resending after a disconnect.
3. Add restore-as-copy and file reservations. Measure scans and previews on large studio projects.

## 2026-12-13 · v0.1 Windows preview

- Rust, Tauri 2, Svelte 5 and TypeScript app with the TPlusPlus wordmark, KalaSetu icon and bridge artwork.
- Native folder picker, local Git status, file search, recent history, per-version paths and bounded raster previews. F5 or focus refreshes the project.
- Verified on Windows with a temporary Git repository. The release executable opened a project and displayed two new PNGs, a modified SVG, and the initial commit with its changed path.
- Tests cover real repositories, an unborn branch, nested folders, Unicode, rename records, stage and conflict states, invalid records and preview path containment.

### Limits of v0.1

Open trusted working copies only. Git can use configured filters. The app has no repository write controls. It does not fetch missing LFS objects. The file list is loaded in memory, displayed in batches of 60 and refreshed on focus or request. Submodule worktree edits aren't scanned. History is limited to 80 commits and 500 displayed paths per commit. Image previews skip files over 64 MiB, unsupported formats and images beyond decoder limits. The executable is unsigned.

See [the roadmap](PLAN.md) for pilot criteria.
