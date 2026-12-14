<script lang="ts">
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import {
    FolderOpen,
    Files,
    History,
    GitBranch,
    RefreshCw,
    Search,
    FolderGit2,
    ArrowRight,
    CircleCheck,
    X,
    AlertCircle,
    GitCommitHorizontal,
    FileDiff,
    CloudDownload,
    CloudUpload,
    HardDrive,
    Save,
    FolderDown,
    Lock,
    Clock3,
    Users,
    Building2,
    ChevronDown,
  } from "@lucide/svelte";
  import RecentProjects from "./RecentProjects.svelte";
  import Preview from "./Preview.svelte";
  import Accounts from "./Accounts.svelte";
  import Studio from "./Studio.svelte";
  import logo from "../assets/kalasetu.svg";
  import brand from "../assets/tplusplus.png";
  import bridge from "../assets/bridge.svg";

  import FileBrowser from "./FileBrowser.svelte";
  import FileStatus from "./FileStatus.svelte";
  import Branches from "./Branches.svelte";
  import Workspaces from "./Workspaces.svelte";
  import {
    bytes,
    basename,
    extension,
    timestamp,
    canRevert,
    type Entry,
  } from "./files";

  let spaces: Workspaces,
    branches: Branches,
    activeSpace = "",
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
  function toggleExpert() {
    expert = !expert;
    localStorage.setItem("kalasetu.expert", String(expert));
  }
  function revert(files: Entry[]) {
    discardPaths = files.filter(canRevert).map((f) => f.path);
    skipped = files.length - discardPaths.length;
    if (discardPaths.length) start("discard");
  }
  type Account = { server: string; login: string };
  let cloneSource: { url: string; account: Account; workspace: string } | null =
    null;
  async function addToSpace(workspace: string, root: string) {
    if (!workspace) return;
    try {
      await spaces.attach(workspace, root, null);
    } catch (e) {
      error = "Project opened. Could not add the shortcut. " + String(e);
    }
  }
  function joinFromBrowser(link: string, account: Account, workspace: string) {
    if (busy || assetBusy) return;
    url = link;
    start("join");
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
  let review: { title: string; detail: string; items: string[] } | null = null;
  let picked: string[] = [];
  let recent: string[] = [];
  let switcher: HTMLDialogElement;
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
  function openRecent(root = "", workspace = "") {
    switcher.close();
    scan(true, root, false, false, workspace);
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
    picked = allPicked ? [] : changes.map((f) => f.path);
  }
  function toggleFile(path: string) {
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
  function start(next: Action) {
    if (busy || assetBusy) return;
    if (next === "join") cloneSource = null;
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
        request: {
          action,
          branch: project.branch,
          head: project.history[0]?.id ?? "",
          paths: action === "discard" ? discardPaths : picked,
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
        await loadRecent().catch(() => {});
        lockPath = "";
        generation++;
        url = "";
        navigate("Files");
        notice = "Project downloaded.";
        await addToSpace(source?.workspace ?? "", result.root);
      } else {
        notice = await invoke<string>("confirm", { progress: progress() });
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
      if (action !== "discard") {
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
        { root },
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
        if (quiet && JSON.stringify(project) === JSON.stringify(result)) return;
        if (project?.branch !== result.branch || project?.root !== result.root)
          picked = [];
        project = result;
        if (open) {
          await loadRecent().catch(() => {});
          lockPath = "";
          message = notice = "";
          await addToSpace(workspace, result.root);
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
    if (e.ctrlKey && e.key === "o") {
      e.preventDefault();
      scan(true);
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

  $: changes = project?.files.filter((f) => f.status !== "Unchanged") ?? [];
  $: query = filter.toLowerCase().trim();
  $: entries = (tab === "Changes" ? changes : (project?.files ?? [])).filter(
    (f) => f.path.toLowerCase().includes(query),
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
<Workspaces
  bind:this={spaces}
  current={project?.root ?? ""}
  {recent}
  bind:active={activeSpace}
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
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <div class="eyebrow">
    KALASETU · {action === "join" ? "NEW PROJECT" : project?.name}
  </div>
  <h2>
    {selecting
      ? expert
        ? "Commit changes before push"
        : "Choose files to upload"
      : (review && expert ? gitLabels[action] + " · " : "") +
        (review?.title ?? labels[action])}
  </h2>
  {#if saved}<p class="saved">
      Saved on this computer. Confirm before uploading.
    </p>{/if}
  {#if busy}
    <p role="status">
      <RefreshCw class="spin" size={18} />
      {action === "join"
        ? "Choose an empty folder and wait for the download…"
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
        Paste a trusted GitHub, Gitea or other Git address. Use your existing
        Git credentials or SSH key.
      </p>
      <input
        class="field"
        aria-label="Clone address"
        placeholder="https://server/team/project.git"
        autocomplete="off"
        bind:value={url}
      />
    {:else if action === "save"}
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
      <button
        class="secondary"
        on:click={() => {
          modal.close();
          studio?.load(true);
        }}>Check sync and compare versions</button
      >
    {/if}
    <div class="actions">
      <button on:click={() => modal.close()}>Cancel</button>
      {#if selecting}<button
          class="primary"
          disabled={!!picked.length && !message.trim()}
          on:click={reviewSelection}
          >{picked.length ? "Review files" : "Review saved versions"}</button
        >
      {:else if review}<button
          class="primary"
          class:reverting={action === "discard"}
          title={tips[action]}
          on:click={execute}
          >{sharing && action === "save"
            ? expert
              ? "Commit and review push"
              : "Save and review upload"
            : labels[action]}</button
        >
      {:else if action === "join"}<button
          class="primary"
          disabled={!url.trim()}
          on:click={execute}>Choose folder</button
        >
      {:else}<button
          class="primary"
          disabled={action === "save" && !message.trim()}
          on:click={prepare}>{problem ? "Retry" : "Review"}</button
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

<dialog bind:this={switcher} aria-labelledby="recent-heading">
  <h2 id="recent-heading">Recent projects</h2>
  <RecentProjects
    paths={recent}
    current={project?.root}
    disabled={busy || !!assetBusy}
    open={openRecent}
    forget={forgetRecent}
  />
  <div class="actions">
    <button on:click={() => switcher.close()}>Cancel</button>
    <button class="primary" on:click={() => openRecent()}
      ><FolderOpen size={17} />Open another folder</button
    >
  </div>
</dialog>

{#if !project}
  <main class="welcome" class:returning={recent.length > 0}>
    <div class="intro">
      <div class="homehead">
        <div class="wordmark"><img src={logo} alt="" />KalaSetu</div>
        <button class="secondary" disabled={busy} on:click={() => spaces.open()}
          ><Building2 size={17} />Workspaces</button
        >
      </div>
      <section>
        {#if recent.length}
          <h1>Recent projects</h1>
          <RecentProjects
            paths={recent}
            disabled={busy}
            open={openRecent}
            forget={forgetRecent}
          />
        {:else}
          <div class="eyebrow">VERSION CONTROL FOR ARTISTS</div>
          <h1>Your work,<br />version by <em>version.</em></h1>
          <p>
            See what changed, preview your artwork and explore your project’s
            history in one place.
          </p>
        {/if}
        <div class="open-actions">
          <button class="primary" disabled={busy} on:click={() => scan(true)}
            ><FolderOpen size={20} />{busy
              ? "Opening…"
              : "Open project"}<ArrowRight size={19} /></button
          >
          <small
            >Drop a trusted Git folder here or press <kbd>Ctrl O</kbd></small
          >
          <button
            class="secondary browse"
            disabled={busy}
            on:click={() => accounts.open()}
            ><Users size={18} />Browse Gitea and GitHub</button
          >
          <button
            class="join"
            disabled={busy}
            title={tips.join}
            on:click={() => start("join")}
            ><FolderDown size={18} />{expert
              ? "Clone from URL"
              : "Join project from a link"}</button
          >
        </div>
      </section>
      <footer>
        <img class="brand" src={brand} alt="TPlusPlus Interactive" /><span
          >v0.5.0 · Desktop preview</span
        >
      </footer>
    </div>
    <img
      class="art"
      src={bridge}
      alt="An arched bridge over a river at sunset"
    />
  </main>
{:else}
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
        class="space-link"
        title="Workspaces · Switch company or connect accounts"
        disabled={busy || !!assetBusy}
        on:click={() => spaces.open()}
        ><Building2 size={17} /><span>{activeSpace || "Workspaces"}</span
        ><ChevronDown size={14} /></button
      >
      <button
        class="project"
        title={project.root + " · Switch project"}
        on:click={() => switcher.showModal()}
        disabled={busy || !!assetBusy}
      >
        <FolderGit2 size={20} /><span>{project.name}</span><FolderOpen
          size={15}
        />
      </button>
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
          title={item.name === "Changes"
            ? "Git status"
            : item.name === "History"
              ? "Git log"
              : "Working tree"}
          on:click={() => navigate(item.name)}
        >
          <svelte:component this={item.icon} size={18} />{expert
            ? { Changes: "Status", Files: "Working tree", History: "Log" }[
                item.name
              ]
            : item.name}
          {#if item.name === "Changes"}<b>{changes.length}</b>{/if}
        </button>
      {/each}
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => branches.open()}><GitBranch size={18} />Branches</button
      >
      <div class="spacer"></div>
      <button
        class="tab"
        disabled={busy || !!assetBusy}
        on:click={() => switcher.showModal()}
        ><Clock3 size={18} />Recent projects</button
      >
      <details class="settings">
        <summary>Project tools</summary>
        <button
          class="tab"
          disabled={busy || !!assetBusy}
          on:click={() => accounts.open()}><Users size={18} />Accounts</button
        >
        <button
          class="tab"
          title={tips.lfs}
          disabled={busy}
          on:click={() => start("lfs")}
          ><HardDrive size={18} />{labels.lfs}</button
        >
        <button
          class="tab"
          disabled={busy}
          title={tips.join}
          on:click={() => start("join")}
          ><FolderDown size={18} />{labels.join}</button
        >
        <button class="tab" disabled={busy} on:click={() => scan(true)}
          ><FolderOpen size={18} />Open project</button
        >
      </details>
      <button
        class="tab expert"
        role="switch"
        aria-checked={expert}
        on:click={toggleExpert}
        title="Switch between artist-friendly labels and traditional Git terms"
        >Expert mode<span class="switch"></span></button
      >
      <img class="brand" src={brand} alt="TPlusPlus Interactive" />
    </aside>
    <section class="content">
      <header>
        <div>
          <h2>
            {expert
              ? { Changes: "Status", Files: "Working tree", History: "Log" }[
                  tab
                ]
              : tab}
          </h2>
          <small
            >{busy
              ? "Reading project…"
              : error
                ? "Refresh needed"
                : "Checked at " + updated}{isHistory &&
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
            title={tips.share}
            disabled={busy || !!assetBusy}
            on:click={() => start("share")}
            ><CloudUpload size={18} />{labels.share}</button
          >
        </div>
        <label
          ><Search size={17} /><input
            type="search"
            placeholder={isHistory ? "Search history" : "Search files"}
            aria-label="Search"
            bind:value={filter}
            on:input={reset}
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
                  : "No files yet"}
          </h3>
          {#if query}<button class="secondary" on:click={() => (filter = "")}
              >Clear search</button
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
              <h3>{basename(current.path)}</h3>
              <p>{current.path}</p>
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
    </section>
  </main>
{/if}
