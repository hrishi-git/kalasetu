# KalaSetu progress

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
