<script lang="ts">
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke } from "./activity";
  import {
    FolderDown,
    Lock,
    Server,
    X,
    ArrowLeft,
    UserRound,
    Search,
    Github,
  } from "@lucide/svelte";
  export let join: (url: string, account: Account, workspace: string) => void;
  export let linked: (workspace: string, account: Account) => Promise<void>;
  let workspace = "",
    fixed = "";
  type Account = { server: string; login: string };
  type Link = { full_name: string; clone_url: string; private: boolean };
  type Page = { account: Account; repos: Link[]; more: boolean };
  let dialog: HTMLDialogElement;
  let list: Account[] = [];
  let server = "",
    login = "",
    problem = "",
    query = "",
    busy = false,
    github = false;
  let results: Page | null = null;
  let number = 1;
  function select(account: Account) {
    github = account.server === "https://github.com";
    server = account.server;
    login = account.login;
    problem = "";
    results = null;
    query = "";
  }
  export async function open(preferred?: Account, target = "") {
    if (dialog.open) return;
    workspace = target;
    fixed = target ? (preferred?.server ?? "") : "";
    dialog.showModal();
    list = await invoke<Account[]>("profiles");
    select(preferred ?? list[0] ?? { server: "", login: "" });
  }
  async function browse(page: number, reconnect = false) {
    busy = true;
    problem = "";
    try {
      results = await invoke<Page>("browse", {
        account: {
          server: server.trim().replace(/\/$/, ""),
          login: login.trim(),
        },
        page,
        reconnect,
      });
      if (workspace && page === 1) await linked(workspace, results.account);
      query = "";
      number = page;
      login = results.account.login;
      list = await invoke("profiles");
    } catch (e) {
      results = null;
      problem = String(e);
    } finally {
      busy = false;
    }
  }
  async function forget(account: Account) {
    list = await invoke("disconnect", { account });
    select(
      list.find((p) => !fixed || p.server === fixed) ?? {
        server: fixed,
        login: "",
      },
    );
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="account-title"
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <DialogHeading
    icon={UserRound}
    id="account-title"
    disabled={busy}
    close={() => dialog.close()}
  >
    {busy
      ? "Connecting to " + (github ? "GitHub" : "Gitea") + "…"
      : results
        ? workspace
          ? "Join a project in " + workspace
          : "Join a project"
        : "Browse projects"}
  </DialogHeading>
  {#if busy}<p>Complete sign-in in Git Credential Manager if prompted.</p>
    <progress aria-label="Loading projects"></progress>
  {:else if results}
    <button class="back" on:click={() => (results = null)}
      ><ArrowLeft size={15} />Accounts</button
    >
    <p>{login} · {server}</p>
    <label
      ><Search size={16} /><input
        aria-label="Filter projects"
        placeholder="Filter this page"
        bind:value={query}
      /></label
    >
    <div class="projects">
      {#each results.repos.filter((r) => r.full_name
          .toLowerCase()
          .includes(query.trim().toLowerCase())) as repo}
        <button
          class="repo"
          title={repo.clone_url}
          on:click={() => {
            dialog.close();
            if (results) join(repo.clone_url, results.account, workspace);
          }}
          ><FolderDown size={17} /><span>{repo.full_name}</span
          >{#if repo.private}<Lock size={14} />{/if}<b>Join</b></button
        >
      {:else}<p>No matching projects on this page.</p>{/each}
    </div>
    <div class="top">
      <button disabled={number === 1} on:click={() => browse(number - 1)}
        >Previous</button
      ><small>Page {number}</small><button
        disabled={!results.more}
        on:click={() => browse(number + 1)}>Next</button
      >
    </div>
  {:else}
    {#if workspace}<p>
        Connecting adds the account to <strong>{workspace}</strong>. Projects
        joined here will appear there too.
      </p>{/if}
    {#if fixed}<strong>{github ? "GitHub" : "Gitea"} · {fixed}</strong>{/if}
    {#if list.some((p) => !fixed || p.server === fixed)}
      <div class="profiles">
        {#each list.filter((p) => !fixed || p.server === fixed) as account}
          <div class="top">
            <button class="profile" on:click={() => select(account)}
              ><UserRound size={15} />{account.login || "Studio server"} · {account.server}</button
            ><button
              title="Forget shortcut only"
              aria-label="Forget account shortcut"
              on:click={() => forget(account)}><X size={15} /></button
            >
          </div>
        {/each}
      </div>
    {/if}
    {#if !fixed}<div class="providers">
        <button
          aria-pressed={!github}
          class:active={!github}
          on:click={() =>
            select(
              list.find((p) => p.server !== "https://github.com") ?? {
                server: "",
                login: "",
              },
            )}><Server size={17} />Gitea</button
        >
        <button
          aria-pressed={github}
          class:active={github}
          on:click={() =>
            select(
              list.find((p) => p.server === "https://github.com") ?? {
                server: "https://github.com",
                login: "",
              },
            )}><Github size={17} />GitHub</button
        >
      </div>
    {/if}
    <form on:submit|preventDefault={() => browse(1)}>
      {#if !github && !fixed}
        <label for="host">Server address</label>
        <input
          class="field"
          id="host"
          type="url"
          required
          placeholder="https://git.studio.example"
          bind:value={server}
        />
      {/if}
      <label for="login">Username {github ? "(optional)" : ""}</label>
      <input
        class="field"
        id="login"
        placeholder="Your account name"
        required={!github}
        bind:value={login}
      />
      <p>
        {github
          ? "Use your GitHub account in Git Credential Manager."
          : "If Git Credential Manager asks for a password, use your Gitea access token with access to your profile and repositories."}
      </p>
      <div class="actions">
        <button
          type="button"
          disabled={!github && (!login.trim() || !server.trim())}
          on:click={() => browse(1, true)}
          ><Lock size={16} />{github
            ? "Sign in again"
            : "Use new token"}</button
        >
        <button class="primary" type="submit"
          ><Server size={16} />Connect and browse</button
        >
      </div>
    </form>
    <small>Forgetting a shortcut leaves Windows credentials in place.</small>
  {/if}
  {#if problem}<p role="alert" class="problem">{problem}</p>{/if}
</dialog>

<style>
  .top,
  .providers {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .providers {
    gap: 8px;
    margin: 18px 0;
    background: var(--tint);
    padding: 5px;
    border-radius: 12px;
  }
  .providers button {
    justify-content: center;
    flex: 1;
  }
  .profile {
    text-align: left;
    overflow-wrap: anywhere;
  }
  .profiles {
    max-height: 104px;
    overflow: auto;
  }
  .projects {
    max-height: 40vh;
    overflow: auto;
  }
  .repo {
    width: 100%;
    text-align: left;
    border-bottom: 1px solid var(--line);
  }
  .repo span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .repo b {
    margin-left: auto;
    color: var(--gold);
  }
  form label {
    background: none;
    border: 0;
    padding: 0;
  }
  form input.field {
    margin: 7px 0 14px;
  }
  .actions {
    margin: 16px 0;
  }
  .back {
    padding-left: 0;
    color: var(--muted);
  }
  p {
    font-size: 13px;
    margin: 10px 0;
  }
</style>
