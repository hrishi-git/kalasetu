<script lang="ts">
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke, report } from "./activity";
  import { onMount } from "svelte";
  import {
    Building2,
    Settings,
    Server,
    FolderGit2,
    Plus,
    X,
    UserRound,
    ArrowRight,
  } from "@lucide/svelte";
  type Account = { server: string; login: string };
  let extensions = "",
    mib = 50;
  type Config = {
    policy?: { extensions: string[]; mib: number };
    vcs: string;
    provider: string;
    server: string;
  };
  export let joinLink: (url: string, workspace: string) => void;
  let editing = false,
    provider = "gitea",
    host = "";
  type Space = {
    settings?: Config;
    name: string;
    accounts: Account[];
    projects: string[];
  };
  export let current: string;
  export let recent: string[];
  export let active = "";
  export let workspaceNames: string[] = [];
  export let openProject: (root: string, workspace?: string) => void;
  export let connect: (a: Account | undefined, workspace: string) => void;
  let dialog: HTMLDialogElement,
    spaces: Space[] = [],
    profiles: Account[] = [],
    name = "",
    projectSpace = "",
    draft = "",
    error = "",
    busy = false;
  let adding = false;
  const same = (a: Account, b: Account) =>
    a.server === b.server && a.login === b.login;
  const short = (p: string) => p.split(/[\\/]/).pop();
  $: space = spaces.find((w) => w.name === name);
  $: workspaceNames = spaces.map((w) => w.name);
  $: active =
    spaces.find((w) => w.name === name && w.projects.includes(current))?.name ??
    spaces.find((w) => w.name === projectSpace && w.projects.includes(current))?.name ??
    spaces.find((w) => w.projects.includes(current))?.name ??
    "";
  $: available = [...new Set([current, ...recent])].filter(
    (p) => p && !space?.projects.includes(p),
  );
  $: other = profiles.filter(
    (a) =>
      a.login &&
      (!space?.settings || a.server === space.settings.server) &&
      !space?.accounts.some((b) => same(a, b)),
  );
  function choose(n: string) {
    // Browsing a different team must not change the open project's policy.
    if (active) projectSpace = active;
    name = n;
    localStorage.setItem("kalasetu.space", n);
    adding = !n;
    const team = spaces.find((w) => w.name === n);
    extensions = (
      team?.settings?.policy?.extensions ?? [
        "psd",
        "blend",
        "fbx",
        "exr",
        "uasset",
        "umap",
      ]
    ).join(", ");
    mib = team?.settings?.policy?.mib ?? 50;
    const server =
      team?.settings?.server ??
      team?.accounts[0]?.server ??
      profiles.find((p) => !p.login)?.server ??
      "";
    provider =
      team?.settings?.provider ??
      (server === "https://github.com" ? "github" : "gitea");
    host = provider === "github" ? "" : server;
    editing = !!team && !team.settings;
    error = "";
  }
  async function load(preferred = "") {
    busy = true;
    try {
      [spaces, profiles] = await Promise.all([
        invoke<Space[]>("workspaces"),
        invoke<Account[]>("profiles"),
      ]);
      const saved = preferred || localStorage.getItem("kalasetu.space");
      choose(
        spaces.find((w) => w.name === saved)?.name ?? spaces[0]?.name ?? "",
      );
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    load();
  });
  export async function attach(
    workspace: string,
    root: string | null,
    account: Account | null,
  ) {
    spaces = await invoke("workspace_edit", {
      action: "attach",
      name: workspace,
      root,
      account,
    });
  }
  export function switchWorkspace(target: string) {
    if (target && spaces.some(w => w.name === target && w.projects.includes(current))) {
      report("Switch workspace");
      choose(target);
    } else {
      open(target || active);
    }
  }
  export function open(preferred = "") {
    report("Open workspaces");
    dialog.showModal();
    draft = "";
    load(preferred);
  }
  async function edit(
    action: string,
    root: string | null = null,
    account: Account | null = null,
  ) {
    busy = true;
    error = "";
    try {
      const target = action === "create" ? draft.trim() : name;
      spaces = await invoke("workspace_edit", {
        action,
        name: target,
        settings:
          action === "configure"
            ? {
                vcs: "git",
                policy: {
                  extensions: [
                    ...new Set(
                      extensions
                        .toLowerCase()
                        .split(/[,\s]+/)
                        .map((v) => v.replace(/^\*?\./, ""))
                        .filter(Boolean),
                    ),
                  ],
                  mib,
                },
                provider,
                server: /^https?:/i.test(host.trim())
                  ? host.trim()
                  : "https://" + host.trim(),
              }
            : null,
        root,
        account,
      });
      if (action === "configure") choose(target);
      if (action === "create") {
        choose(target);
        draft = "";
      }
      if (action === "delete") choose(spaces[0]?.name ?? "");
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  function browse(a?: Account) {
    dialog.close();
    const server = space?.settings?.server;
    connect(
      a ??
        (server
          ? (space?.accounts.find((p) => p.server === server) ?? {
              server,
              login: "",
            })
          : undefined),
      name,
    );
  }
</script>

<dialog bind:this={dialog} aria-labelledby="space-title">
  <DialogHeading
    id="space-title"
    icon={Building2}
    disabled={busy}
    close={() => dialog.close()}>Workspaces</DialogHeading
  >
  <p>
    Keep a team’s projects and accounts together. Switch teams without signing
    out.
  </p>
  {#if spaces.length}<div class="chips">
      {#each spaces as w}<button
          class:active={w.name === name && !adding}
          disabled={busy}
          on:click={() => {
            report("Select workspace");
            choose(w.name);
          }}><Building2 size={16} />{w.name}</button
        >{/each}
      <button class="secondary" disabled={busy} on:click={() => (adding = true)}
        ><Plus size={15} />New workspace</button
      >
    </div>
  {/if}
  {#if adding}
    <label class="field-label" for="workspace-name">New workspace</label>
    <form on:submit|preventDefault={() => edit("create")}>
      <input
        class="field"
        placeholder="Company or team name"
        id="workspace-name"
        maxlength="60"
        bind:value={draft}
      /><button class="primary" disabled={busy || !draft.trim()}
        ><Plus size={16} />Create</button
      >
    </form>
  {:else if space}
    <section>
      <div class="bar">
        <strong><Server size={16} /> Workspace settings</strong>
        {#if space.settings}<button
            disabled={busy}
            on:click={() => {
              if (editing) choose(name);
              else editing = true;
            }}><Settings size={15} />{editing ? "Cancel" : "Edit"}</button
          >{/if}
      </div>
      {#if editing}
        <form class="setup" on:submit|preventDefault={() => edit("configure")}>
          <label
            >Version control<select aria-label="Workspace version control"
              ><option>Git</option></select
            ></label
          >
          <label
            >Hosting service<select bind:value={provider}
              ><option value="gitea">Gitea</option><option value="github"
                >GitHub</option
              ><option value="other">Other Git server</option></select
            ></label
          >
          {#if provider !== "github"}<label class="wide"
              >Server address<input
                class="field"
                required
                placeholder="git.studio.example"
                bind:value={host}
              /></label
            >{/if}
          <small class="wide"
            >Used when joining projects. Existing projects keep their original
            server.</small
          >
          <label class="wide"
            >Suggest large file storage for these extensions<input
              class="field"
              bind:value={extensions}
              placeholder="psd, blend, exr"
            /></label
          >
          <label class="wide"
            >Also suggest it for files this large (MiB)<input
              class="field"
              required
              type="number"
              min="1"
              max="4096"
              bind:value={mib}
            /></label
          >
          <small class="wide"
            >These files also qualify for automatic reservations when enabled in
            a project. Shared tracking rules require separate approval.</small
          >
          <button
            class="primary wide"
            disabled={busy || (provider !== "github" && !host.trim())}
            >Save workspace settings</button
          >
        </form>
      {:else if space.settings}
        {@const config = space.settings}
        <small
          >Git · {config.provider === "github"
            ? "GitHub"
            : config.provider === "gitea"
              ? "Gitea"
              : "Custom server"} · {config.server}</small
        >
        <button
          class="primary"
          disabled={busy}
          on:click={() => {
            if (config.provider === "other") {
              dialog.close();
              joinLink(config.server + "/", name);
            } else browse();
          }}>Join a project <ArrowRight size={15} /></button
        >
      {/if}
    </section>
    <h3>Projects</h3>
    {#each space.projects as p}
      <div class="bar item">
        <button
          disabled={busy || p === current}
          on:click={() => {
            dialog.close();
            openProject(p);
          }}
          ><FolderGit2 size={17} /><span
            >{short(p)}{p === current ? " · Open" : ""}<small>{p}</small></span
          ></button
        >
        <button
          disabled={busy}
          title="Remove shortcut only"
          aria-label={"Remove " + p}
          on:click={() => edit("remove", p)}><X size={15} /></button
        >
      </div>
    {:else}<small
        >Add an open or recent project. Its files stay in the same folder.</small
      >{/each}
    {#if available.length}
      <select
        aria-label="Add project"
        disabled={busy}
        on:change={(e) => {
          const el = e.currentTarget;
          const path = el.value;
          el.selectedIndex = 0;
          if (path) edit("attach", path);
        }}
        ><option value="">+ Add open or recent project</option>
        {#each available as p}<option value={p}>{short(p)} · {p}</option
          >{/each}</select
      >
    {/if}
    <button
      disabled={busy}
      on:click={() => {
        dialog.close();
        openProject("", name);
      }}>Add another folder <ArrowRight size={14} /></button
    >
    {#if space.accounts.length || (space.settings && space.settings.provider !== "other")}<h3
      >
        Team accounts
      </h3>{/if}
    {#each space.accounts as a}
      <div class="bar item">
        <button
          disabled={busy ||
            !space.settings ||
            a.server !== space.settings.server ||
            space.settings.provider === "other"}
          on:click={() => browse(a)}
          ><UserRound size={16} />{a.login} · {a.server}</button
        >
        <button
          disabled={busy}
          aria-label={"Unlink " + a.login}
          title="Forget this workspace sign-in. Git transfer credentials stay in Windows."
          on:click={() => edit("remove", null, a)}><X size={15} /></button
        >
      </div>
    {/each}
    {#if space.settings && space.settings.provider !== "other"}{#each other as a}<button
          disabled={busy}
          on:click={() => edit("attach", null, a)}
          ><Plus size={16} />Add {a.login} · {a.server}</button
        >{/each}
      <button
        class="secondary"
        disabled={busy}
        on:click={() =>
          browse({ server: space?.settings?.server ?? "", login: "" })}
        ><Plus size={15} />Connect account</button
      >{/if}
    {#if !space.projects.length && !space.accounts.length}<button
        class="delete"
        disabled={busy}
        on:click={() => edit("delete")}>Remove empty workspace</button
      >{/if}
  {/if}
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
</dialog>

<style>
  section {
    background: var(--tint);
    padding: 14px 18px;
    border-radius: 18px;
    margin-top: 16px;
    overflow-wrap: anywhere;
  }
  strong {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .setup {
    display: grid;
    grid-template-columns: 1fr 1fr;
    margin-top: 10px;
  }
  .setup label {
    margin: 0;
    padding: 0;
    display: block;
    background: none;
    border: 0;
  }
  .setup select {
    margin-top: 4px;
  }
  .wide {
    grid-column: 1/-1;
  }

  dialog {
    width: min(630px, 90vw);
  }
  .bar,
  .chips,
  form {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bar {
    justify-content: space-between;
  }
  form .primary {
    margin: 0;
    flex: none;
  }
  .chips {
    flex-wrap: wrap;
  }
  .item {
    background: var(--tint);
    margin-bottom: 6px;
    border-radius: 10px;
  }
  button {
    text-align: left;
    overflow-wrap: anywhere;
    min-width: 0;
  }
  button span {
    min-width: 0;
  }
  small {
    display: block;
    margin: 4px 0;
  }
  select {
    width: 100%;
    margin-top: 12px;
  }
  .delete {
    color: var(--muted);
    margin-top: 22px;
  }
</style>
