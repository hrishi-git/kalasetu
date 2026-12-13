# KalaSetu by TPlusPlus · Development plan

## Product identity

Use **KalaSetu** for the app name and **KalaSetu by TPlusPlus** on the welcome screen, installer, About page, release notes and documentation. Use the [TPlusPlus logo](assets/tplusplus.png) at its original proportions. Pair the brand's yellow and red with neutral work surfaces so artists can judge colors accurately. Use words and icons alongside status colors.

## Product goal

An artist can join a project, tell who is editing an asset, share a revision and recover an earlier version without learning Git terminology. A developer can work in the same checkout with ordinary Git tools. Existing repositories and remotes remain usable if the app is uninstalled.

Start on Windows with a real Gitea project and a GitHub test repository. Validate macOS early and include it in the parity release. These are proposed priorities, subject to the studio's actual platform and tool mix.

## The first five minutes

1. **Join project** from an invite or URL, or open a local folder. Show the destination, estimated download when known, free space and account. Offer browser sign-in where available. Diagnose access, LFS and lock support independently.
2. **Open for editing** from a thumbnail. Check freshness and request a reservation before launching the associated app. Show the owner's name if taken. If offline, say “Working offline · no reservation” and offer a local copy.
3. **Review changes** in a visual list. Group related files, such as Unity assets and their .meta files. Show deletions separately. Preview before and after when possible. Show a filename and icon immediately if decoding takes time.
4. **Share changes** with a short editable summary. Show exactly which files and earlier unpublished revisions will travel together. Save a local version first. Report “Saved on this computer” until publication is confirmed. Offer Retry after interruptions.
5. **Get updates** shows incoming work and download size when available. Checking in the background never changes open work. **History** opens older versions as copies. Restoring creates a new change after protecting the current version.

Keep branches, staging, remotes and diagnostic logs in an expandable technical view. Show technical actions when the project requires them, for example “Send for review” on protected branches.

## Architecture

- Rust workspace with a headless core, a Tauri desktop shell, and a Svelte/TypeScript interface. Keep workflow decisions and recovery in Rust. Prototype the change list and keyboard navigation before building a full asset browser.
- Use Git and Git LFS executables for repository operations. Pass structured arguments, parse machine-readable output, handle unusual paths, and use the user's credential manager or SSH agent. Ship a tested toolchain with the installer after licensing review. Avoid global Git configuration changes.
- Support standard SSH and HTTPS URLs without a provider API. Add Gitea and GitHub adapters for discovery, authentication and review requests. Support custom server URLs and private certificate authorities. Never disable certificate verification.
- Maintain a local SQLite cache for file status, thumbnails, transfer history and operation recovery. Combine filesystem notifications with periodic Git reconciliation. Serialize writes per checkout and recheck state after external changes. Bound preview worker memory and cache size. Treat repository content as untrusted and require trust before running project scripts.
- Choose one shared lock authority per project. Use Git LFS locks where tested and supported. For consistent live presence, automatic reservations and shared review data, offer a self-hostable Rust service backed by PostgreSQL with live updates. Store project metadata there and keep asset bytes on the Git/LFS host. Verify repository access and revoke stale memberships. Never silently switch lock authorities during outages.
- Explain that reservations are advisory for clients that ignore them. Test host enforcement separately. Where strict prevention is required, validate server-side controls before promising it. Warn on external edits and try to reserve immediately, while acknowledging that two users may already have edited the file.

## Publication and recovery contract

1. Inspect the branch, index, ongoing operations, selected paths, linked files, lock ownership and LFS rules. Pause on an existing merge or unrelated staged work until the user can review it. Never silently include another tool's staged changes.
2. Record the starting revision and selected files. Create a local commit of the reviewed work and verify its contents. Protect unselected and untracked work from updates. Stop if the checkout changes unexpectedly.
3. Fetch and compare. Fast-forward when safe. For divergent history, integrate in isolation or pause for review. Preserve both sides of binary conflicts, including their LFS objects. Offer named copies outside the project when duplicate asset IDs would break references.
4. Push normally with LFS checks. On rejection, refresh and explain the next action. On interruption, check remote history before retrying. Confirm the remote contains the revision before reporting success and releasing relevant reservations. Report failed unlocks separately.
5. No automatic force push, hard reset, destructive cleanup or history rewrite. On restart reconcile the operation journal with Git and the remote before resuming.

## Delivery plan

Indicative elapsed effort for one experienced full-time engineer with regular artist testing. Re-estimate after the first two weeks.

| Phase | Scope | Exit test |
| --- | --- | --- |
| Weeks 1–2 | Interview artists, record baseline tasks, inventory parity, prototype the UI and prove the Rust Git workflow | Two checkouts exchange a large asset on Gitea and GitHub. Document lock, auth and recovery behavior on each. |
| Weeks 3–6 | Windows installer, join/open, change review, image previews, local versions, share, updates, history and restore | An artist completes the daily loop without a terminal on a clean PC. |
| Weeks 7–10 | Reservations, offline retries, conflict recovery, external Git compatibility and protected-branch handling | Two users edit the same asset, disconnect and recover both versions. Unsupported capabilities are clearly labeled. |
| Weeks 11–12 | Pilot on a copy of a studio project, tune performance and fix usability issues | Pass the pilot criteria below. Extend the pilot if any work is lost or shared unexpectedly. |
| After pilot | Deliver parity in releases by workflow | Track each capability against a reference task and a repeatable acceptance test. |

### Parity backlog

| Area | Work beyond the pilot |
| --- | --- |
| Git | Branch creation and switching, merge, conflict tools, revert, undo unpublished commits, shelves, submodules, review requests, multiple remotes |
| Large projects | Selective checkout, remote browsing, on-demand previews, LFS policies, cache management, transfer queues, cross-branch warnings |
| Asset browser | PSD, EXR, Blender, FBX, glTF, OBJ, Unreal assets, audio, video, sequences, visual comparisons, search and favorites |
| Team workflows | Live lock ownership, bulk reservations, admin recovery, activity, comments, approvals, tags, attributes, tasks and folder templates |
| Studio integrations | Prioritize the studio's main editor, then Unreal, Unity and creative tools as needed. Include editor build distribution, automation hooks and Python scripting. |
| Deployment | Signed Windows and macOS builds, updates and rollback, accessible controls, self-hosting, SSO, backup and restore |
| Additional storage | Evaluate shared folders, NAS, cloud drives and Lore separately based on studio demand. |

Maintain a versioned checklist with workflow, platform, provider, priority, test fixture, observed result and known gaps. Verify each capability against actual studio workflows before marking it complete.

## Pilot criteria

- Test with five artists using comparable project copies. Alternate between KalaSetu and the current studio workflow. Measure time, mistakes and requests for help for joining, sharing, updating and restoring. Target at least four of five completing all four tasks unaided and a 20% lower median total time than the studio baseline with no increase in errors.
- Require zero lost versions, unexpected uploads or false success messages in tests for interrupted transfers, disk exhaustion, expired credentials, missing LFS objects, remote races, stale locks, case-only renames, Unicode paths and edits from another Git client. Compare file hashes after recovery.
- Benchmark cold open, warm status, memory, thumbnail latency and bandwidth on a representative project and a synthetic 100,000-file checkout. Set performance budgets on actual artist hardware in week one.

## First sprint tickets

1. Select a sanitized project sample, primary editor and two test accounts. Check [Gitea LFS configuration](https://docs.gitea.com/administration/git-lfs-setup/) and test each host with a disposable repository.
2. Set up Rust, Windows build tools and CI. Build a two-checkout integration harness with a local bare remote and LFS fixtures.
3. Implement read-only repository inspection and show changed files with safe previews. Include a repo with pre-staged work and an external Git client.
4. Implement one selected-file share, remote verification, update and restore-as-copy. Interrupt a push and verify recovery.
5. Run the same script on both hosts, test lock contention and record gaps. If neither host provides the required locking behavior, move the minimal coordination service into the pilot and revise the estimate.
6. Observe artists using the prototype and prioritize fixes before expanding scope.
