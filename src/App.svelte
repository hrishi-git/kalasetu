<script lang="ts">
  import { invoke, report } from "./activity";
  import { Channel } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import {
    FolderOpen,
    Files,
    History,
    GitBranch,
    RefreshCw,
    Search,
    FolderGit2,
    Undo2,
    ClipboardCheck,
    Link2,
    CircleCheck,
    X,
    AlertCircle,
    GitCommitHorizontal,
    FileDiff,
    CloudDownload,
    CloudUpload,
    HardDrive,
    Save,
    Lock,
    ChevronDown,
  } from "@lucide/svelte";
  import Preview from "./Preview.svelte";
  import Accounts from "./Accounts.svelte";
  import Managed from "./Managed.svelte";
  import { Building2 } from "@lucide/svelte";
  let managed: Managed,
    readOnly = false,
    attention = false;
  function pauseStudio() {
    if (!project) return;
    if (busy || assetBusy) {
      setTimeout(pauseStudio, 500);
      return;
    }
    document
      .querySelectorAll<HTMLDialogElement>("dialog[open]")
      .forEach((d) => d.close());
    home();
    managed.open();
  }
  import Editors from "./Editors.svelte";
  import { Blocks } from "@lucide/svelte";
  let editors: Editors;
  import Library from "./Library.svelte";
  import { Library as LibraryIcon } from "@lucide/svelte";
  let library: Library;
  import Team from "./Team.svelte";
  import { Star, Radio } from "@lucide/svelte";
  let team: Team;
  import Timeline from "./Timeline.svelte";
  let timeline: Timeline;
  import Studio from "./Studio.svelte";
  import logo from "../assets/kalasetu.svg";
  import brand from "../assets/tplusplus.png";
  import Welcome from "./Welcome.svelte";
  import Preferences from "./Settings.svelte";
  import Console from "./Console.svelte";
  import { Settings, House } from "@lucide/svelte";
  let prefs: Preferences;
  let availableUpdate = "";
  let joinedSpace = "";
  function home() {
    if (busy || assetBusy) return;
    generation++;
    owners = {};
    current = undefined;
    project = null;
    selection = filter = notice = error = url = message = lockPath = "";
    picked = [];
    report("Return to home", true);
  }
  import DialogHeading from "./DialogHeading.svelte";
  const actionIcons = {
    save: Save,
    share: CloudUpload,
    join: Link2,
    lfs: HardDrive,
    discard: Undo2,
    update: CloudDownload,
  };

  import FileBrowser from "./FileBrowser.svelte";
  import FileStatus from "./FileStatus.svelte";
  import Branches from "./Branches.svelte";
  import Workspaces from "./Workspaces.svelte";
  import {
    bytes,
    basename,
    companions,
    isPinned,
    extension,
    timestamp,
    canRevert,
    type Entry,
  } from "./files";

  let spaces: Workspaces,
    branches: Branches,
    activeSpace = "",
    workspaceNames: string[] = [],
    current: Entry | undefined;
  async function branchDone(msg: string) {
    picked = [];
    message = lockPath = "";
    notice = msg;
    navigate("Files");
    await scan(false);
  }
  function reviewEntries(
    items: string[],
    kind: Action,
    files: Entry[],
  ): Entry[] {
    const index = new Map(files.map((f) => [f.path, f]));
    return items.map((item) => {
      const i = kind === "save" ? item.indexOf(" · ") : -1;
      const path = i < 0 ? item : item.slice(i + 3);
      const status = i < 0 ? "Modified" : item.slice(0, i);
      return {
        ...index.get(path),
        path,
        status: i < 0 ? (index.get(path)?.status ?? status) : status,
      };
    });
  }
  type Version = { id: string; author: string; date: string; title: string };
  type Project = {
    fingerprint: string;
    name: string;
    root: string;
    branch: string;
    files: Entry[];
    history: Version[];
  };
  const tabs = [
    { name: "Changes", icon: FileDiff },
    { name: "Files", icon: Files },
    { name: "History", icon: History },
    { name: "Favorites", icon: Star },
  ];
  let project: Project | null = null;
  let busy = false,
    error = "",
    filter = "",
    tab = "Changes",
    selection = "";
  let generation = 0,
    list: HTMLElement,
    updated = "";
  let details: Promise<Entry[]> = Promise.resolve([]);
  type Action = "save" | "update" | "share" | "lfs" | "join" | "discard";
  let accounts: Accounts;
  let studio: Studio;
  let discardPaths: string[] = [];
  let skipped = 0;
  let expert = localStorage.getItem("kalasetu.expert") === "true";

  function revert(files: Entry[]) {
    discardPaths = files.filter(canRevert).map((f) => f.path);
    skipped = files.length - discardPaths.length;
    if (discardPaths.length) start("discard");
  }
  type Account = { server: string; login: string };
  let cloneSource: { url: string; account: Account; workspace: string } | null =
    null;
  async function addToSpace(workspace: string, root: string) {
    try {
      if (workspace) await spaces.attach(workspace, root, null);
      spaces.opened(root, workspace);
    } catch (e) {
      error = "Project opened. Could not add the shortcut. " + String(e);
    }
  }
  function joinFromBrowser(link: string, account: Account, workspace: string) {
    if (busy || assetBusy) return;
    start("join");
    url = link;
    cloneSource = { url: link, account, workspace };
    execute();
  }
  const gitLabels = {
    save: "Commit",
    share: "Push",
    update: "Pull",
    lfs: "Set up Git LFS",
    join: "Clone",
    discard: "Discard changes",
  };
  const tips = {
    save: "Git commit · Save selected changes locally",
    share: "Git push · Review and send local commits to the server",
    update: "Git pull --ff-only · Review incoming commits before updating",
    lfs: "Git LFS install and track · Configure large files",
    join: "Git clone · Download a working copy",
    discard:
      "Git restore --worktree --source=HEAD · Discard local changes after backup",
  };
  $: labels = expert
    ? gitLabels
    : {
        save: "Save version",
        share: "Upload changes",
        update: "Pull updates",
        lfs: "Enable large files",
        join: "Join project",
        discard: "Undo changes",
      };
  let modal: HTMLDialogElement;
  let action: Action = "save";
  let rulePaths: string[] = [];
  let resumeUpload = false;
  let review: {
    untracked_assets: string[];
    title: string;
    detail: string;
    items: string[];
  } | null = null;
  let picked: string[] = [];
  let recent: string[] = [];

  async function loadRecent() {
    recent = await invoke<string[]>("recent");
  }
  async function forgetRecent(root: string) {
    try {
      recent = await invoke<string[]>("forget", { root });
    } catch (e) {
      error = String(e);
    }
  }
  function openRecent(root = "", workspace = "", resume = false) {
    scan(true, root, false, false, workspace, resume);
  }
  let grid = false,
    sharing = false,
    saved = false,
    selecting = false,
    background = false;
  let progressText = "",
    assetBusy = "",
    lockPath = "",
    lockInfo: { mine: boolean; owner: string } | null = null;
  $: pickedSet = new Set(picked);
  $: allPicked = changes.length > 0 && picked.length === changes.length;
  function toggleAll() {
    report("Change selection for all files");
    picked = allPicked ? [] : changes.map((f) => f.path);
  }
  function toggleFile(path: string) {
    report("Change file selection");
    picked = pickedSet.has(path)
      ? picked.filter((p) => p !== path)
      : [...picked, path];
  }
  function progress() {
    progressText = "";
    const c = new Channel<string>();
    c.onmessage = (line) => (progressText = line);
    return c;
  }
  onMount(() => {
    loadRecent().catch(() => {});
    const timer = setInterval(() => {
      if (project && !document.hidden && !assetBusy && !error)
        scan(false, "", true);
    }, 12000);
    report("KalaSetu ready");
    const drop = () => scan(true, "", false, true);
    window.addEventListener("project-drop", drop);
    return () => {
      clearInterval(timer);
      window.removeEventListener("project-drop", drop);
    };
  });
  async function reservation(path: string, operation: string) {
    if (busy || assetBusy) return;
    error = notice = lockPath = "";
    assetBusy = "Checking reservation…";
    try {
      lockInfo = await invoke("reservation", { path, action: operation });
      lockPath = path;
      if (operation !== "check")
        notice =
          operation === "lock" ? "Reserved for you." : "Reservation released.";
    } catch (e) {
      error = String(e);
    } finally {
      assetBusy = "";
    }
  }
  async function restore(id: string, path: string) {
    if (busy || assetBusy) return;
    assetBusy = "Restoring a copy…";
    error = notice = "";
    try {
      if (await invoke<boolean>("restore", { id, path })) {
        notice = "Restored a separate copy.";
        await scan(false);
      }
    } catch (e) {
      error = String(e);
    } finally {
      assetBusy = "";
    }
  }
  let message = "",
    url = "",
    problem = "",
    notice = "";
  function start(next: Action, assets: string[] = []) {
    resumeUpload = assets.length > 0 && sharing;
    rulePaths = assets;
    if (busy || assetBusy) return;
    report("Open " + next + " dialog");
    if (next === "join") {
      cloneSource = null;
      joinedSpace = "";
    }
    sharing = next === "share";
    saved = false;
    selecting = sharing && changes.length > 0;
    action = next;
    problem = error = notice = "";
    review = null;
    modal.showModal();
    if (!selecting && next !== "join" && next !== "save") prepare();
  }
  function reviewSelection() {
    action = picked.length ? "save" : "share";
    selecting = false;
    prepare();
  }
  async function prepare() {
    if (!project || busy) return;
    busy = true;
    problem = "";
    try {
      review = await invoke("prepare", {
        progress: progress(),
        workspace: activeSpace,
        request: {
          action,
          branch: project.branch,
          head: project.history[0]?.id ?? "",
          paths:
            action === "discard"
              ? discardPaths
              : action === "lfs"
                ? rulePaths
                : picked,
          message,
        },
      });
    } catch (e) {
      problem = String(e);
      if (sharing && action === "save") selecting = true;
    } finally {
      busy = false;
    }
  }
  async function execute() {
    if (busy) return;
    busy = true;
    problem = "";
    try {
      if (action === "join") {
        const source = cloneSource?.url === url.trim() ? cloneSource : null;
        const result = await invoke<Project | null>("join", {
          account: source?.account ?? null,
          progress: progress(),
          url: url.trim(),
        });
        if (!result) return;
        project = result;
        updated = new Date().toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        });
        await loadRecent().catch(() => {});
        lockPath = "";
        generation++;
        url = "";
        navigate("Files");
        notice = "Project downloaded.";
        await addToSpace(source?.workspace ?? joinedSpace, result.root);
      } else {
        notice = await invoke<string>("confirm", {
          action,
          progress: progress(),
        });
        if (action === "lfs" && rulePaths.length) {
          project = await invoke<Project>("refresh");
          generation++;
          if (
            project.files.some(
              (f) => f.path === ".gitattributes" && f.status !== "Unchanged",
            ) &&
            !picked.includes(".gitattributes")
          )
            picked = [...picked, ".gitattributes"];
          action = "save";
          sharing = resumeUpload;
          review = null;
          busy = false;
          await prepare();
          return;
        }
        if (action === "save" && sharing) {
          saved = true;
          review = null;
          action = "share";
          message = "";
          picked = [];
          project = await invoke<Project>("refresh");
          generation++;
          navigate("Changes");
          busy = false;
          await prepare();
          return;
        }
        if (action === "save") navigate("Changes");
      }
      if (action !== "discard" && action !== "lfs") {
        message = "";
        picked = [];
      }
      lockPath = "";
      modal.close();
    } catch (e) {
      problem = String(e);
      review = null;
      if (sharing && action === "save") selecting = true;
      return;
    } finally {
      busy = false;
    }
    await scan(false);
  }
  const prettyDate = (date: string) => timestamp(Date.parse(date) * 1000);
  function navigate(next: string) {
    report("View " + next);
    tab = next;
    filter = "";
    reset();
  }
  function reset() {
    selection = "";
    if (list) list.scrollTop = 0;
  }
  async function scan(
    open: boolean,
    root = "",
    quiet = false,
    dropped = false,
    workspace = "",
    resume = false,
  ) {
    if (
      busy ||
      document.querySelector("dialog[open]") ||
      (!open && !project) ||
      (open && assetBusy) ||
      (quiet && background)
    )
      return;
    const before = generation;
    if (quiet) background = true;
    else {
      busy = true;
      error = "";
    }
    try {
      const result = await invoke<Project | null>(
        dropped ? "open_drop" : root ? "reopen" : open ? "choose" : "refresh",
        { root, known: quiet ? project?.fingerprint : null },
      );
      if (
        quiet &&
        (before !== generation ||
          busy ||
          document.querySelector("dialog[open]") ||
          assetBusy)
      )
        return;
      if (result) {
        if (project?.branch !== result.branch || project?.root !== result.root)
          picked = [];
        project = result;
        if (open) {
          await loadRecent().catch(() => {});
          lockPath = "";
          message = notice = "";
          if (resume) spaces.opened(result.root, workspace);
          else await addToSpace(workspace, result.root);
          picked = [];
        } else {
          const valid = new Set(
            result.files
              .filter((f) => f.status !== "Unchanged")
              .map((f) => f.path),
          );
          picked = picked.filter((p) => valid.has(p));
        }
        generation++;
        updated = new Date().toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        });
        if (open)
          navigate(
            result.files.some((f) => f.status !== "Unchanged")
              ? "Changes"
              : "Files",
          );
      }
    } catch (e) {
      error = String(e) || "Unable to read this project.";
      if (resume) {
        spaces.unavailable(workspace, root, error);
        error = "";
      }
    } finally {
      if (quiet) background = false;
      else busy = false;
    }
  }
  function shortcut(e: KeyboardEvent) {
    if (document.querySelector("dialog[open]")) {
      if (e.key === "F5" || (e.ctrlKey && ["o", "r"].includes(e.key)))
        e.preventDefault();
      return;
    }
    if (e.ctrlKey && project && !busy && !assetBusy) {
      if (e.key === "f") {
        e.preventDefault();
        document.querySelector<HTMLInputElement>("header input")?.focus();
        return;
      }
      if (/^[1-4]$/.test(e.key)) {
        e.preventDefault();
        navigate(tabs[Number(e.key) - 1].name);
        return;
      }
      if (e.key === "h" && current && !isHistory) {
        e.preventDefault();
        timeline.open(current.path);
        return;
      }
    }
    if (e.ctrlKey && e.key === "o") {
      e.preventDefault();
      if (project) home();
      else scan(true);
    }
    if (e.key === "F5" || (e.ctrlKey && e.key === "r")) {
      e.preventDefault();
      scan(false);
    }
    if (e.key === "Escape") {
      filter = "";
      error = "";
    }
  }

  let owners: Record<string, string> = {};
  let pins = new Set<string>();
  $: key = "kalasetu.pins." + (project?.root ?? "");
  $: pins = readPins(key);
  function readPins(id: string): Set<string> {
    try {
      return new Set<string>(JSON.parse(localStorage.getItem(id) ?? "[]"));
    } catch {
      return new Set();
    }
  }
  function pin(path: string) {
    const next = new Set(pins);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    localStorage.setItem(key, JSON.stringify([...next]));
    pins = next;
    report("Change favorite");
  }
  $: changes = project?.files.filter((f) => f.status !== "Unchanged") ?? [];
  $: linked = companions(changes, pickedSet);
  function includeLinked() {
    picked = [...picked, ...linked];
    report("Include related metadata");
  }
  $: query = filter.toLowerCase().trim();
  $: entries = (tab === "Changes" ? changes : (project?.files ?? [])).filter(
    (f) =>
      (tab !== "Favorites" || isPinned(f.path, pins)) &&
      f.path.toLowerCase().includes(query),
  );
  $: versions =
    project?.history.filter((v) =>
      [v.author, v.title, v.id].some((s) => s.toLowerCase().includes(query)),
    ) ?? [];
  $: isHistory = tab === "History";
  $: count = isHistory ? versions.length : entries.length;

  $: version = versions.find((v) => v.id === selection) ?? versions[0];
  $: if (isHistory && version)
    details = invoke<Entry[]>("revision", { id: version.id });
</script>

<svelte:window on:keydown={shortcut} on:focus={() => scan(false)} />
<Managed
  bind:this={managed}
  root={project?.root ?? ""}
  bind:readOnly
  bind:attention
  pause={pauseStudio}
/>
<Editors bind:this={editors} root={project?.root ?? ""} />
<Preferences
  studio={() => managed.open()}
  {attention}
  editors={() => editors.open()}
  bind:this={prefs}
  bind:available={availableUpdate}
  bind:expert
  project={!!project}
  large={() => start("lfs")}
  accounts={() => accounts.open()}
/>
<Workspaces
  joinLink={(link, name) => {
    start("join");
    url = link;
    joinedSpace = name;
  }}
  bind:this={spaces}
  current={project?.root ?? ""}
  {recent}
  bind:active={activeSpace}
  bind:workspaceNames
  openProject={openRecent}
  connect={(a, name) => accounts.open(a, name)}
/>
<Accounts
  bind:this={accounts}
  join={joinFromBrowser}
  linked={(name, account) => spaces.attach(name, null, account)}
/>
<dialog
  bind:this={modal}
  aria-labelledby="action-title"
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <DialogHeading
    id="action-title"
    icon={actionIcons[action]}
    context={action === "join" ? "" : project?.name}
    disabled={busy}
    close={() => modal.close()}
  >
    {selecting
      ? expert
        ? "Commit changes before push"
        : "Choose files to upload"
      : (review && expert ? gitLabels[action] + " · " : "") +
        (review?.title ?? labels[action])}
  </DialogHeading>
  {#if saved}<p class="saved">
      Saved on this computer. Confirm before uploading.
    </p>{/if}
  {#if busy}
    <p role="status">
      <RefreshCw class="spin" size={18} />
      {action === "join"
        ? "Choose an empty folder and wait for the download…"
        : action === "share"
          ? review
            ? "Rechecking the server and uploading…"
            : "Checking for team updates before uploading…"
          : review
            ? "Applying your changes…"
            : "Checking the project…"}
    </p>
    <progress
      aria-label="Transfer progress"
      value={progressText.match(/(\d+)%/)?.[1]
        ? Number(progressText.match(/(\d+)%/)?.[1])
        : undefined}
      max="100"
    ></progress>
    {#if progressText}<small>{progressText}</small>{/if}
  {:else}
    {#if review}
      <p>{review.detail}</p>
      {#if action === "save" && review.untracked_assets.length}
        <div class="saved" role="alert">
          <strong>Enable large file storage (Git LFS) before saving?</strong>
          <p>
            {review.untracked_assets[0]}{review.untracked_assets.length > 1
              ? " and " + (review.untracked_assets.length - 1) + " more"
              : ""} will use regular Git storage. This can make downloads slower or
            cause the server to reject the upload.
          </p>
          <button
            class="secondary"
            on:click={() => {
              if (review) {
                modal.close();
                start("lfs", review.untracked_assets);
              }
            }}><HardDrive size={16} />Review LFS rules</button
          >
        </div>
      {/if}
      {#if action === "discard" && skipped}<p class="saved">
          {skipped} ineligible {skipped === 1 ? "file stays" : "files stay"} untouched.
          New and staged files are protected.
        </p>{/if}
      {#if action === "share"}<p>
          All {review.items.length} pending versions below will be sent together,
          including earlier saves.
        </p>
      {:else if sharing}<p>
          Save these files locally, then review all pending versions before
          uploading.
        </p>{/if}
      <div class="review">
        {#if action === "save" || action === "discard"}
          <FileBrowser
            files={reviewEntries(review.items, action, changes)}
            {generation}
            live
            review
          />
        {:else}
          {#each review.items as item}<div class="path">{item}</div>{/each}
        {/if}
      </div>
    {:else if selecting}
      <p>
        Select all project changes or choose individual files. With no files
        selected, only previously saved versions will be reviewed.
      </p>
      <div class="savebar">
        <button class="secondary" on:click={toggleAll}
          >{allPicked ? "Clear all" : "Select all"}</button
        >
        {#if linked.length}<button
            title="Add changed Unity .meta and Godot .uid files"
            on:click={includeLinked}>Include metadata ({linked.length})</button
          >{/if}
        <b>{picked.length} of {changes.length} selected</b>
      </div>
      <div class="review upload-files">
        <FileBrowser
          files={changes}
          selected={pickedSet}
          toggle={toggleFile}
          live
          {generation}
        />
      </div>
      {#if picked.length}<input
          class="field"
          aria-label="Version description"
          placeholder="What did you change?"
          maxlength="300"
          bind:value={message}
        />{/if}
    {:else if action === "join"}
      <p>
        Paste the project link from GitHub, Gitea or another Git host. You’ll
        choose an empty folder next.
      </p>
      <label class="field-label" for="clone-address">Project link</label>
      <input
        class="field"
        id="clone-address"
        placeholder="https://server/team/project.git"
        autocomplete="off"
        bind:value={url}
      />
    {:else if action === "save"}
      {#if linked.length}<button
          class="secondary"
          title="Add changed Unity .meta and Godot .uid files"
          on:click={includeLinked}
          >Include related metadata ({linked.length})</button
        >{/if}
      <p>
        {picked.length} selected · {expert
          ? "Commit locally first. Push when ready."
          : "Save locally first. Upload when you’re ready."}
      </p>
      <input
        class="field"
        aria-label="Version description"
        maxlength="300"
        placeholder="What did you change?"
        bind:value={message}
      />
    {/if}
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    {#if problem && (action === "share" || action === "update")}
      {#if action === "share" && problem.includes("Pull updates before uploading.")}<button
          class="secondary"
          on:click={() => {
            modal.close();
            start("update");
          }}>Review team updates</button
        >{:else}
        <button
          class="secondary"
          on:click={() => {
            modal.close();
            studio?.load(true);
          }}>Check for updates and compare versions</button
        >{/if}
    {/if}
    <div class="actions">
      <button on:click={() => modal.close()}><X size={16} />Cancel</button>
      {#if selecting}<button
          class="primary"
          disabled={!!picked.length && !message.trim()}
          on:click={reviewSelection}
          ><ClipboardCheck size={16} />{picked.length
            ? "Review files"
            : "Review saved versions"}</button
        >
      {:else if review}<button
          class="primary"
          class:reverting={action === "discard"}
          title={tips[action]}
          on:click={execute}
          ><svelte:component this={actionIcons[action]} size={16} />{review
            .untracked_assets.length
            ? expert
              ? "Commit without LFS"
              : "Save without LFS"
            : sharing && action === "save"
              ? expert
                ? "Commit and review push"
                : "Save and review upload"
              : labels[action]}</button
        >
      {:else if action === "join"}<button
          class="primary"
          disabled={!url.trim()}
          on:click={execute}><FolderOpen size={17} />Choose folder</button
        >
      {:else}<button
          class="primary"
          disabled={action === "save" && !message.trim()}
          on:click={prepare}
          >{#if problem}<RefreshCw size={16} />{:else}<ClipboardCheck
              size={16}
            />{/if}{problem ? "Retry" : "Review"}</button
        >{/if}
    </div>
  {/if}
</dialog>
{#if notice}<button class="notice" on:click={() => (notice = "")}
    ><CircleCheck size={17} />{notice}<X size={16} /></button
  >{/if}
{#if error}
  <div class="error" role="alert">
    <AlertCircle size={19} /><span>{error}</span><button
      aria-label="Close error"
      on:click={() => (error = "")}><X size={16} /></button
    >
  </div>
{/if}

{#if !project}
  <Welcome
    {busy}
    {expert}
    {recent}
    open={openRecent}
    forget={forgetRecent}
    workspaces={() => spaces.open()}
    update={availableUpdate}
    settings={() => prefs.open()}
    join={() => {
      url = "";
      start("join");
    }}
  />
{:else}
  <Library
    bind:this={library}
    root={project.root}
    files={project.files}
    {generation}
    refresh={() => scan(false)}
  />
  <Team
    bind:this={team}
    branch={project.branch}
    refresh={() => studio.load(true)}
  />
  <Timeline
    bind:this={timeline}
    head={project.history[0]?.id ?? ""}
    refreshed={() =>
      branchDone("Version restored locally. Review it in Changes.")}
  />
  <Branches
    bind:this={branches}
    root={project.root}
    current={project.branch}
    head={project.history[0]?.id ?? ""}
    dirty={!!changes.length}
    done={branchDone}
  />
  <main class="workspace">
    <aside>
      <div class="wordmark"><img src={logo} alt="" />KalaSetu</div>
      <button
        class="tab"
        title="Open, join or switch projects (Ctrl+O)"
        disabled={busy || !!assetBusy}
        on:click={home}><House size={18} />Home</button
      >
      <div class="workspace-picker">
        <Building2 size={17} />
        <div>
          <small>Workspace</small>
          <select
            aria-label="Switch workspace"
            title={activeSpace || "Choose a workspace"}
            disabled={busy || !!assetBusy}
            value={activeSpace ? workspaceNames.indexOf(activeSpace) + 1 : 0}
            on:change={(event) => {
              const picker = event.currentTarget;
              const target = workspaceNames[Number(picker.value) - 1];
              picker.value = String(workspaceNames.indexOf(activeSpace) + 1);
              spaces.switchWorkspace(target ?? "");
            }}
          >
            {#if !activeSpace}<option disabled value={0}>No workspace</option>{/if}
            {#each workspaceNames as name, i}
              <option value={i + 1}>{name}</option>
            {/each}
            <option value={-1}>Join or manage workspaces…</option>
          </select>
        </div>
        <ChevronDown size={15} />
      </div>
      <div
        style="display:flex;align-items:center;gap:8px;border-radius:12px"
        class="project"
        title={project.root}
      >
        <FolderGit2 size={20} /><span>{project.name}</span>
      </div>
      <button
        class="branch"
        disabled={busy || !!assetBusy}
        title="Branches · Create, switch, merge or end a branch"
        on:click={() => branches.open()}
      >
        <GitBranch size={17} /><span>{project.branch}</span><ChevronDown
          size={15}
        /></button
      >
      <div class="eyebrow">PROJECT</div>
      {#each tabs as item}
        <button
          class="tab"
          class:active={tab === item.name}
          aria-pressed={tab === item.name}
          title={item.name === "Favorites"
            ? "Pinned files and folders (Ctrl+4)"
            : item.name === "Changes"
              ? "Git status"
              : item.name === "History"
                ? "Git log"
                : "Working tree"}
          on:click={() => navigate(item.name)}
        >
          <svelte:component this={item.icon} size={18} />{expert
            ? {
                Changes: "Status",
                Files: "Working tree",
                History: "Log",
                Favorites: "Favorites",
              }[item.name]
            : item.name}
          {#if item.name === "Changes"}<b>{changes.length}</b>{/if}
        </button>
      {/each}
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => branches.open()}><GitBranch size={18} />Branches</button
      >
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => team.open()}><Radio size={18} />Team activity</button
      >
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => library.open()}
        ><LibraryIcon size={18} />Asset library</button
      >
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => editors.open()}
        ><Blocks size={18} />Creative apps</button
      >
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => managed.open()}
        ><Building2 size={18} />{attention
          ? "Review cleanup"
          : readOnly
            ? "Studio · Read only"
            : "Studio"}</button
      >
      <div class="spacer"></div>
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => prefs.open()}
        ><Settings size={18} />{availableUpdate
          ? "Update available"
          : "Settings"}</button
      >
      <img class="brand" src={brand} alt="TPlusPlus Interactive" />
    </aside>
    <section class="content">
      <header>
        <div>
          <h2>
            {expert
              ? {
                  Changes: "Status",
                  Files: "Working tree",
                  History: "Log",
                  Favorites: "Favorites",
                }[tab]
              : tab}
          </h2>
          <small
            >{busy
              ? "Reading project…"
              : error
                ? "Refresh needed"
                : "Local scan · " + updated}{isHistory &&
            project.history.length === 80
              ? " · Latest 80 versions"
              : ""}</small
          >
        </div>
        <div class="transfers" role="group" aria-label="Server actions">
          <button
            class="secondary"
            title={tips.update}
            disabled={busy || !!assetBusy}
            on:click={() => start("update")}
            ><CloudDownload size={18} />{labels.update}</button
          >
          <button
            class="primary"
            title={readOnly ? "Read-only Studio project" : tips.share}
            disabled={busy || !!assetBusy || readOnly}
            on:click={() => start("share")}
            ><CloudUpload size={18} />{labels.share}</button
          >
        </div>
        <label
          ><Search size={17} /><input
            type="search"
            title="Search (Ctrl+F)"
            placeholder={isHistory ? "Search history" : "Search files"}
            aria-label="Search"
            bind:value={filter}
            on:input={() => {
              reset();
              report("Filter project view");
            }}
          /></label
        >
        <button
          class="refresh"
          title="Refresh (F5)"
          aria-label="Refresh"
          disabled={busy}
          on:click={() => scan(false)}
          ><RefreshCw size={18} class={busy ? "spin" : ""} /></button
        >
      </header>
      {#key project.root}
        <Studio
          workspace={activeSpace}
          bind:owners
          bind:this={studio}
          files={project.files}
          {expert}
          root={project.root}
          head={project.history[0]?.id ?? ""}
          branch={project.branch}
          {generation}
          disabled={busy || !!assetBusy}
          refresh={() => scan(false)}
          feedback={(s) => (notice = s)}
        />
      {/key}
      {#if !count}
        <div class="empty">
          <CircleCheck size={36} />
          <h3>
            {query
              ? "No matches"
              : isHistory
                ? "No saved versions"
                : tab === "Changes"
                  ? "No local edits"
                  : tab === "Favorites"
                    ? "No favorites yet"
                    : "No files yet"}
          </h3>
          {#if query}<button class="secondary" on:click={() => (filter = "")}
              >Clear search</button
            >
          {:else if tab === "Favorites"}<p>
              Right-click a file to pin it or its folder here.
            </p>
            <button class="secondary" on:click={() => navigate("Files")}
              >Browse files</button
            >
          {:else if tab === "Changes"}<p>Your project has no local changes.</p>
            <button class="secondary" on:click={() => navigate("Files")}
              >Browse files</button
            >{/if}
        </div>
      {:else}
        <div class="split">
          <div class="rows" bind:this={list}>
            {#if isHistory}
              <div class="caption">
                {count}
                {expert ? "commits" : "versions"}
              </div>
              {#each versions as v (v.id)}
                <button
                  class="row"
                  class:selected={version.id === v.id}
                  on:click={() => (selection = v.id)}
                >
                  <GitCommitHorizontal size={22} />
                  <div>
                    <strong>{v.title}</strong><small
                      >{v.author} · {prettyDate(v.date)}</small
                    >
                  </div>
                </button>
              {/each}
            {:else}
              {#if tab === "Changes"}
                <div class="savebar">
                  <button
                    title="Includes every change, even outside the current search"
                    on:click={toggleAll}
                    >{allPicked ? "Clear all" : "Select all"} ({changes.length})</button
                  >
                  <button
                    class="primary"
                    title={tips.save}
                    disabled={busy || !picked.length}
                    on:click={() => start("save")}
                    ><Save size={16} />{labels.save} ({picked.length})</button
                  >
                </div>
              {/if}
              {#key project.root + "|" + tab}
                <FileBrowser
                  files={entries}
                  {generation}
                  {expert}
                  live
                  bind:focused={current}
                  bind:grid
                  selected={tab === "Changes" ? pickedSet : new Set()}
                  toggle={tab === "Changes" ? toggleFile : undefined}
                  {pins}
                  {pin}
                  {owners}
                  launch={(file) => editors.open(file)}
                  organize={(file) => library.open(file)}
                  history={(file) => timeline.open(file)}
                  undo={revert}
                  all={changes}
                  disabled={busy || !!assetBusy}
                />
              {/key}
            {/if}
          </div>
          <article>
            {#if isHistory}
              <div class="eyebrow">SAVED VERSION</div>
              <h3>{version.title}</h3>
              <p>
                {version.author} · {new Date(version.date).toLocaleString()}
              </p>
              <code>{version.id.slice(0, 10)}</code>
              {#if assetBusy}<p role="status">{assetBusy}</p>{/if}
              {#await details}<p>Reading files…</p>
              {:then paths}
                <h4>Files changed</h4>
                <small>Time saved · Git file size</small>
                <FileBrowser
                  files={paths.map((f) => ({
                    ...f,
                    modified: Date.parse(version.date) * 1000,
                  }))}
                  actionLabel="Restore copy"
                  action={(f) => restore(version.id, f.path)}
                  disabled={busy || !!assetBusy}
                />
              {:catch problem}<p>{String(problem)}</p>{/await}
            {:else if current}
              <div class="eyebrow">FILE DETAILS</div>
              <Preview
                path={current.path}
                deleted={current.status === "Deleted"}
                {generation}
              />
              {@const pinned = pins.has(current.path)}
              <div class="file-heading">
                <h3>{basename(current.path)}</h3>
                <button
                  disabled={busy || !!assetBusy}
                  title="File history (Ctrl+H)"
                  aria-label="File history"
                  aria-keyshortcuts="Control+h"
                  on:click={() => current && timeline.open(current.path)}
                  ><History size={16} /></button
                >
                <button
                  title={pinned ? "Unpin file" : "Pin file"}
                  aria-label="Pin file"
                  aria-pressed={pinned}
                  on:click={() => current && pin(current.path)}
                  ><Star
                    size={16}
                    fill={pinned ? "currentColor" : "none"}
                  /></button
                >
              </div>
              {#if current.path !== basename(current.path)}<p>
                  {current.path}
                </p>{/if}
              <FileStatus status={current.status} staged={!!current.staged} />
              <dl class="metadata">
                <dt>File type</dt>
                <dd>
                  {extension(current.path).toUpperCase() || "No extension"}
                </dd>
                <dt>Size on disk</dt>
                <dd>{bytes(current.size)}</dd>
                <dt>Last modified</dt>
                <dd>{timestamp(current.modified)}</dd>
                <dt>Branch</dt>
                <dd>{project.branch}</dd>
              </dl>
              {#if current.from}<p>Previously {current.from}</p>{/if}
              {#if !["Deleted", "New", "Conflict"].includes(current.status)}
                <div class="reservation">
                  <div class="eyebrow">FILE RESERVATION</div>
                  {#if lockPath !== current.path && Object.hasOwn(owners, current.path)}<p
                    >
                      Reserved by {owners[current.path]}
                    </p>{/if}
                  {#if lockPath === current.path && lockInfo}<p>
                      {lockInfo.mine
                        ? "Reserved by you"
                        : "Reserved by " + lockInfo.owner}
                    </p>{/if}
                  {#if assetBusy}<p role="status">{assetBusy}</p>
                  {:else}
                    <button
                      class="secondary"
                      disabled={busy}
                      title="Git LFS locks"
                      on:click={() =>
                        current && reservation(current.path, "check")}
                      ><Lock size={16} />{expert
                        ? "List LFS locks"
                        : "Check availability"}</button
                    >
                    {#if lockPath === current.path && (!lockInfo || lockInfo.mine)}
                      <button
                        class="secondary"
                        disabled={busy}
                        title={lockInfo ? "Git LFS unlock" : "Git LFS lock"}
                        on:click={() =>
                          current &&
                          reservation(
                            current.path,
                            lockInfo ? "unlock" : "lock",
                          )}
                        >{lockInfo
                          ? expert
                            ? "LFS unlock"
                            : "Release reservation"
                          : expert
                            ? "LFS lock"
                            : "Reserve for editing"}</button
                      >
                    {/if}
                  {/if}
                </div>
              {/if}
            {:else}<p>Choose a file to see its details.</p>{/if}
          </article>
        </div>
      {/if}
      <Console saveLog={() => prefs.saveLog()} />
    </section>
  </main>
{/if}

<style>
  .file-heading {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }
  .file-heading h3 {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .file-heading button {
    width: 30px;
    height: 30px;
    padding: 0;
    justify-content: center;
    color: var(--muted);
    border-radius: 7px;
  }
  .file-heading button:hover,
  .file-heading button:focus-visible {
    color: var(--ink);
  }
  .file-heading button[aria-pressed="true"] {
    color: var(--gold);
  }
  :global(html[data-compact="true"]) .file-heading button {
    width: 26px;
    height: 26px;
  }
</style>
