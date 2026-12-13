# KalaSetu progress

## 2026-12-13 · v0.1 Windows preview

- Rust, Tauri 2, Svelte 5 and TypeScript app with the TPlusPlus wordmark, KalaSetu icon and bridge artwork.
- Native folder picker, local Git status, file search, recent history, per-version paths and bounded raster previews. F5 or focus refreshes the project.
- Verified on Windows with a temporary Git repository. The release executable opened a project and displayed two new PNGs, a modified SVG, and the initial commit with its changed path.
- Tests cover real repositories, an unborn branch, nested folders, Unicode, rename records, stage and conflict states, invalid records and preview path containment.

### Current limits

Open trusted working copies only. Git can use configured filters. The app has no repository write controls. It does not fetch missing LFS objects. The file list is loaded in memory, displayed in batches of 60 and refreshed on focus or request. Submodule worktree edits aren't scanned. History is limited to 80 commits and 500 displayed paths per commit. Image previews skip files over 64 MiB, unsupported formats and images beyond decoder limits. The executable is unsigned.

### Next checkpoint

1. Test selected-file local versions in a temporary checkout. Preserve unrelated staged and untracked work, block unresolved merges and detect changes after review.
2. Add an explicit share confirmation listing all unpublished versions and the destination. Test failed and interrupted pushes with a local bare remote. Verify the remote commit before showing success.
3. Add safe updates and clone, then verify on disposable Gitea and GitHub projects with LFS.
4. Measure status and preview performance on studio-size projects and add incremental refresh and caching.

See [the roadmap](PLAN.md) for pilot criteria.
