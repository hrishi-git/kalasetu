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
    Eye,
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
    if (busy || (!open && !project)) return;
    busy = true;
    error = "";
    try {
      const result = await invoke<Project | null>(open ? "choose" : "refresh");
      if (result) {
        project = result;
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
      </section>
      <footer>
        <img class="brand" src={brand} alt="TPlusPlus Interactive" /><span
          >v0.1 · Read-only preview</span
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
      <div class="spacer"></div>
      <button class="tab" disabled={busy} on:click={() => scan(true)}
        ><FolderOpen size={18} />Open project</button
      >
      <div class="mode"><Eye size={16} />Read-only · v0.1</div>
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
                  ? "All caught up"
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
              {#each entries.slice(0, limit) as f (f.path)}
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
                  {#if f.status !== "Unchanged"}<span class={"tag " + f.status}
                      >{f.status}</span
                    >{/if}
                </button>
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
