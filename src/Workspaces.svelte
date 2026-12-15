<script lang="ts">
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import {
    Building2,
    FolderGit2,
    Plus,
    X,
    UserRound,
    ArrowRight,
  } from "@lucide/svelte";
  type Account = { server: string; login: string };
  type Space = { name: string; accounts: Account[]; projects: string[] };
  export let current: string;
  export let recent: string[];
  export let active = "";
  export let openProject: (root: string, workspace?: string) => void;
  export let connect: (a: Account | undefined, workspace: string) => void;
  let dialog: HTMLDialogElement,
    spaces: Space[] = [],
    profiles: Account[] = [],
    name = "",
    draft = "",
    error = "",
    busy = false;
  let adding = false;
  const same = (a: Account, b: Account) =>
    a.server === b.server && a.login === b.login;
  const short = (p: string) => p.split(/[\\/]/).pop();
  $: space = spaces.find((w) => w.name === name);
  $: active =
    spaces.find((w) => w.name === name && w.projects.includes(current))?.name ??
    spaces.find((w) => w.projects.includes(current))?.name ??
    "";
  $: available = [...new Set([current, ...recent])].filter(
    (p) => p && !space?.projects.includes(p),
  );
  $: other = profiles.filter(
    (a) => a.login && !space?.accounts.some((b) => same(a, b)),
  );
  function choose(n: string) {
    name = n;
    localStorage.setItem("kalasetu.space", n);
    adding = !n;
    error = "";
  }
  async function load() {
    busy = true;
    try {
      [spaces, profiles] = await Promise.all([
        invoke<Space[]>("workspaces"),
        invoke<Account[]>("profiles"),
      ]);
      const saved = localStorage.getItem("kalasetu.space");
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
  export function open() {
    dialog.showModal();
    draft = "";
    load();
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
        root,
        account,
      });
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
    connect(a, name);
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
          on:click={() => choose(w.name)}
          ><Building2 size={16} />{w.name}</button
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
    <h3>Hosting accounts</h3>
    {#each space.accounts as a}
      <div class="bar item">
        <button disabled={busy} on:click={() => browse(a)}
          ><UserRound size={16} />{a.login} · {a.server}</button
        >
        <button
          disabled={busy}
          aria-label={"Unlink " + a.login}
          title="Remove account shortcut from this workspace"
          on:click={() => edit("remove", null, a)}><X size={15} /></button
        >
      </div>
    {/each}
    {#each other as a}<button
        disabled={busy}
        on:click={() => edit("attach", null, a)}
        ><Plus size={16} />Add {a.login} · {a.server}</button
      >{/each}
    <button class="secondary" disabled={busy} on:click={() => browse()}
      ><Plus size={15} />Connect account</button
    >
    {#if !space.projects.length && !space.accounts.length}<button
        class="delete"
        disabled={busy}
        on:click={() => edit("delete")}>Remove empty workspace</button
      >{/if}
  {/if}
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
</dialog>

<style>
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
