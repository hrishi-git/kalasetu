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
  type Link = {
    full_name: string;
    clone_url: string;
    private: boolean;
    permissions?: { push: boolean };
    archived: boolean;
  };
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
  let remember = true,
    otp = false,
    advanced = false,
    selectedLogin = "",
    selectedServer = "";
  $: saved = !!login && login === selectedLogin && server === selectedServer;
  function select(account: Account) {
    github = account.server === "https://github.com";
    server = account.server;
    login = selectedLogin = account.login;
    selectedServer = server;
    remember = true;
    advanced = otp = false;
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
  async function browse(page: number, reconnect = false, fresh = false) {
    busy = true;
    problem = "";
    try {
      results = await invoke<Page>("browse", {
        account: {
          server: server.trim().replace(/\/$/, ""),
          login: login.trim(),
        },
        page,
        options: {
          workspace,
          remember: github || remember,
          otp: otp && !reconnect,
          method: reconnect
            ? "token"
            : saved && !fresh && remember
              ? "saved"
              : "password",
        },
      });
      if (workspace && page === 1 && (github || remember))
        await linked(workspace, results.account);
      query = "";
      number = page;
      login = results.account.login;
      if (remember) {
        selectedLogin = login;
        selectedServer = server;
      }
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
  {#if busy}<p>
      {github
        ? "Complete sign-in in Git Credential Manager."
        : "Complete sign-in in the Windows prompt if asked."}
    </p>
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
          >{#if repo.private}<Lock size={14} />{/if}<b
            >{repo.archived || repo.permissions?.push === false
              ? "Join read only"
              : "Join"}</b
          ></button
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
        Projects joined here will appear in <strong>{workspace}</strong>.
      </p>{/if}
    {#if fixed}<strong>{github ? "GitHub" : "Gitea"} · {fixed}</strong>{/if}
    {#if !workspace && list.some((p) => !fixed || p.server === fixed)}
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
      <label for="login"
        >{github ? "Username (optional)" : "Gitea email or username"}</label
      >
      <input
        class="field"
        id="login"
        placeholder={github ? "Your account name" : "artist@studio.example"}
        autocomplete="username"
        required={!github}
        bind:value={login}
      />
      {#if github}
        <p>Use your GitHub account in Git Credential Manager.</p>
        <div class="actions">
          <button type="button" on:click={() => browse(1, true)}
            ><Lock size={16} />Sign in again</button
          ><button type="submit" class="primary">Connect and browse</button>
        </div>
      {:else}
        <p>
          {saved && remember
            ? "Use the saved sign-in or enter your Gitea password when Windows asks."
            : "Enter your existing Gitea password in the Windows prompt."}
        </p>
        <label class="check"
          ><input type="checkbox" bind:checked={remember} />{workspace
            ? "Remember me in this workspace"
            : "Remember me on this computer"}</label
        >
        {#if remember}<small
            >Windows protects the sign-in. Git Credential Manager can reuse it
            for HTTPS transfers on this server.</small
          >{/if}
        <div class="actions">
          <button
            class="primary"
            type="submit"
            disabled={!login.trim() || !server.trim()}
            ><Lock size={16} />{saved && remember
              ? "Continue as " + login
              : "Sign in"}</button
          >
        </div>
        <details bind:open={advanced}>
          <summary>Advanced sign-in</summary>
          <label class="check"
            ><input type="checkbox" bind:checked={otp} />Use an authenticator
            code after the password</label
          >
          <small
            >For security keys or servers that block password access, use a
            Gitea access token. Git transfers may also require a token.</small
          >
          <div class="actions">
            <button
              type="button"
              disabled={!login.trim() || !server.trim()}
              on:click={() => browse(1, false, true)}
              >Enter password again</button
            >
            <button
              class="secondary"
              type="button"
              disabled={!login.trim() || !server.trim()}
              on:click={() => browse(1, true)}>Use access token</button
            >
          </div>
        </details>
      {/if}
    </form>
    {#if !workspace}<small
        >Forgetting an account here leaves Git’s transfer credentials and
        workspace sign-ins in place.</small
      >{/if}
  {/if}
  {#if problem}<p role="alert" class="problem">{problem}</p>{/if}
</dialog>

<style>
  .check {
    margin: 12px 0;
    padding: 0;
    border: none;
    background: none;
    display: flex;
    gap: 9px;
  }
  .check input {
    width: 16px;
    height: 16px;
    flex: none;
    accent-color: var(--gold);
  }
  details {
    margin-top: 14px;
  }
  summary {
    cursor: pointer;
  }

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
