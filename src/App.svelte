<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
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
  } from "@lucide/svelte";
  import Preview from "./Preview.svelte";
  import logo from "../assets/kalasetu.svg";
  import brand from "../assets/tplusplus.png";
  import bridge from "../assets/bridge.svg";

  type Entry = {
    path: string;
    status: string;
    staged: boolean;
    from: string | null;
  };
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
    limit = 60,
    list: HTMLElement,
    updated = "";
  let details: Promise<string[]> = Promise.resolve([]);
  type Action = "save" | "update" | "share" | "lfs" | "join";
  const labels = {
    save: "Save version",
    share: "Share",
    update: "Get updates",
    lfs: "Enable large files",
    join: "Join project",
  };
  let modal: HTMLDialogElement;
  let action: Action = "save";
  let review: { title: string; detail: string; items: string[] } | null = null;
  let picked: string[] = [];
  let message = "",
    url = "",
    problem = "",
    notice = "";
  function start(next: Action) {
    if (busy) return;
    action = next;
    problem = error = notice = "";
    review = null;
    modal.showModal();
    if (next !== "join" && next !== "save") prepare();
  }
  async function prepare() {
    if (!project || busy) return;
    busy = true;
    problem = "";
    try {
      review = await invoke("prepare", {
        request: {
          action,
          branch: project.branch,
          head: project.history[0]?.id ?? "",
          paths: picked,
          message,
        },
      });
    } catch (e) {
      problem = String(e);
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
        const result = await invoke<Project | null>("join", {
          url: url.trim(),
        });
        if (!result) return;
        project = result;
        generation++;
        url = "";
        navigate("Files");
        notice = "Project downloaded.";
      } else {
        notice = await invoke<string>("confirm");
        if (action === "save") navigate("Changes");
      }
      message = "";
      picked = [];
      modal.close();
    } catch (e) {
      problem = String(e);
      review = null;
      return;
    } finally {
      busy = false;
    }
    await scan(false);
  }
  const basename = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  const directory = (path: string) =>
    path.slice(0, path.lastIndexOf("/") + 1) || "Project root";
  const prettyDate = (date: string) =>
    new Date(date).toLocaleDateString(undefined, {
      day: "numeric",
      month: "short",
      year: "numeric",
    });
  function navigate(next: string) {
    tab = next;
    filter = "";
    reset();
  }
  function reset() {
    selection = "";
    limit = 60;
    if (list) list.scrollTop = 0;
  }
  async function scan(open: boolean) {
    if (busy || modal?.open || (!open && !project)) return;
    busy = true;
    error = "";
    try {
      const result = await invoke<Project | null>(open ? "choose" : "refresh");
      if (result) {
        project = result;
        if (open) {
          message = notice = "";
          picked = [];
        } else
          picked = picked.filter((p) =>
            result.files.some((f) => f.path === p && f.status !== "Unchanged"),
          );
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
      busy = false;
    }
  }
  function shortcut(e: KeyboardEvent) {
    if (modal?.open) {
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
  $: current = entries.find((f) => f.path === selection) ?? entries[0];
  $: version = versions.find((v) => v.id === selection) ?? versions[0];
  $: if (isHistory && version)
    details = invoke<string[]>("revision", { id: version.id });
</script>

<svelte:window on:keydown={shortcut} on:focus={() => scan(false)} />
<dialog
  bind:this={modal}
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <div class="eyebrow">
    KALASETU · {action === "join" ? "NEW PROJECT" : project?.name}
  </div>
  <h2>{review?.title ?? labels[action]}</h2>
  {#if busy}
    <p role="status">
      <RefreshCw class="spin" size={18} />
      {action === "join"
        ? "Choose an empty folder and wait for the download…"
        : review
          ? "Applying your changes…"
          : "Checking the project…"}
    </p>
  {:else}
    {#if review}
      <p>{review.detail}</p>
      <div class="review">
        {#each review.items as item}<div class="path">{item}</div>{/each}
      </div>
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
        {picked.length} selected · Save locally first. Share when you’re ready.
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
    <div class="actions">
      <button on:click={() => modal.close()}>Cancel</button>
      {#if review}<button class="primary" on:click={execute}
          >{labels[action]}</button
        >
      {:else if action === "join"}<button
          class="primary"
          disabled={!url.trim()}
          on:click={execute}>Choose folder</button
        >
      {:else}<button
          class="primary"
          disabled={action === "save" && !message.trim()}
          on:click={prepare}>{problem ? "Check again" : "Review"}</button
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
  <main class="welcome">
    <div class="intro">
      <div class="wordmark"><img src={logo} alt="" />KalaSetu</div>
      <section>
        <div class="eyebrow">VERSION CONTROL FOR ARTISTS</div>
        <h1>Your work,<br />version by <em>version.</em></h1>
        <p>
          See what changed, preview your artwork and explore your project’s
          history in one place.
        </p>
        <button class="primary" disabled={busy} on:click={() => scan(true)}
          ><FolderOpen size={20} />{busy
            ? "Opening…"
            : "Open project"}<ArrowRight size={19} /></button
        >
        <small>Choose a trusted local Git folder <kbd>Ctrl O</kbd></small>
        <button class="join" disabled={busy} on:click={() => start("join")}
          ><FolderDown size={18} />Join project from a link</button
        >
      </section>
      <footer>
        <img class="brand" src={brand} alt="TPlusPlus Interactive" /><span
          >v0.2 · Desktop preview</span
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
  <main class="workspace">
    <aside>
      <div class="wordmark"><img src={logo} alt="" />KalaSetu</div>
      <button
        class="project"
        title={project.root + " · Switch project"}
        on:click={() => scan(true)}
        disabled={busy}
      >
        <FolderGit2 size={20} /><span>{project.name}</span><FolderOpen
          size={15}
        />
      </button>
      <div class="branch">
        <GitBranch size={15} /><span>{project.branch}</span>
      </div>
      <div class="eyebrow">WORKSPACE</div>
      {#each tabs as item}
        <button
          class="tab"
          class:active={tab === item.name}
          aria-pressed={tab === item.name}
          on:click={() => navigate(item.name)}
        >
          <svelte:component this={item.icon} size={18} />{item.name}
          {#if item.name === "Changes"}<b>{changes.length}</b>{/if}
        </button>
      {/each}
      <button class="tab" disabled={busy} on:click={() => start("update")}
        ><CloudDownload size={18} />Get updates</button
      >
      <button class="tab" disabled={busy} on:click={() => start("share")}
        ><CloudUpload size={18} />Share</button
      >
      <div class="spacer"></div>
      <button class="tab" disabled={busy} on:click={() => start("lfs")}
        ><HardDrive size={18} />Enable large files</button
      >
      <button class="tab" disabled={busy} on:click={() => start("join")}
        ><FolderDown size={18} />Join project</button
      >
      <button class="tab" disabled={busy} on:click={() => scan(true)}
        ><FolderOpen size={18} />Open project</button
      >
      <img class="brand" src={brand} alt="TPlusPlus Interactive" />
    </aside>
    <section class="content">
      <header>
        <div>
          <h2>{tab}</h2>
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
            <div class="caption">
              {count.toLocaleString()}
              {isHistory ? "version" : "file"}{count === 1 ? "" : "s"}
            </div>
            {#if isHistory}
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
                    on:click={() =>
                      (picked = picked.length
                        ? []
                        : entries.map((f) => f.path))}
                    >{picked.length ? "Clear" : "Select listed"}</button
                  >
                  <button
                    class="primary"
                    disabled={busy || !picked.length}
                    on:click={() => start("save")}
                    ><Save size={16} />Save version ({picked.length})</button
                  >
                </div>
              {/if}
              {#each entries.slice(0, limit) as f (f.path)}
                <div class="fileline">
                  {#if tab === "Changes"}<input
                      type="checkbox"
                      aria-label={"Include " + f.path}
                      value={f.path}
                      bind:group={picked}
                    />{/if}
                  <button
                    class="row"
                    class:selected={current.path === f.path}
                    title={f.path}
                    on:click={() => (selection = f.path)}
                  >
                    <Preview
                      path={f.path}
                      small
                      deleted={f.status === "Deleted"}
                      {generation}
                    />
                    <div>
                      <strong>{basename(f.path)}</strong><small
                        >{directory(f.path)}</small
                      >
                    </div>
                    {#if f.status !== "Unchanged"}<span
                        class={"tag " + f.status}>{f.status}</span
                      >{/if}
                  </button>
                </div>
              {/each}
              {#if limit < count}<button
                  class="secondary more"
                  on:click={() => (limit += 60)}>Show more files</button
                >{/if}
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
              {#await details}<p>Reading files…</p>
              {:then paths}<h4>Files changed · {paths.length}</h4>
                {#each paths.slice(0, 500) as path}<div class="path">
                    {path}
                  </div>{/each}
                {#if paths.length > 500}<p>Showing the first 500 files.</p>{/if}
              {:catch problem}<p>{String(problem)}</p>{/await}
            {:else}
              <div class="eyebrow">FILE PREVIEW</div>
              <Preview
                path={current.path}
                deleted={current.status === "Deleted"}
                {generation}
              />
              <h3>{basename(current.path)}</h3>
              <p>{current.path}</p>
              <span class={"tag " + current.status}>{current.status}</span>
              {#if current.staged}<span class="tag">In Git’s staging area</span
                >{/if}
              {#if current.from}<p>Previously {current.from}</p>{/if}
            {/if}
          </article>
        </div>
      {/if}
    </section>
  </main>
{/if}
