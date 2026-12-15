<script lang="ts">
  import DialogHeading from "./DialogHeading.svelte";
  import { polling, notify, invoke } from "./activity";
  import {
    ArrowDown,
    ArrowUp,
    Cloud,
    CloudOff,
    Lock,
    ArchiveRestore,
    RefreshCw,
    GitMerge,
    File,
    Check,
    X,
  } from "@lucide/svelte";
  import FileBrowser from "./FileBrowser.svelte";
  import { onMount } from "svelte";
  import type { Entry } from "./files";
  export let files: Entry[];
  export let expert: boolean;
  export let workspace = "";
  export let root: string;
  export let head: string;
  export let branch: string;
  export let generation: number;
  export let disabled: boolean;
  export let refresh: () => Promise<void>;
  export let feedback: (message: string) => void;
  type Sync = {
    branch: string;
    head: string;
    incoming: number | null;
    outgoing: number | null;
    pending: boolean;
    automatic: boolean;
    held: string[];
    message: string;
    online: boolean;
    tip: string;
  };
  type Backup = { size?: number; id: string; path: string; created: number };
  type Plan = {
    head: string;
    remote: string;
    branch: string;
    incoming: string[];
    conflicts: string[];
  };
  let state: Sync | null = null,
    checking = false,
    working = false;
  export let owners: Record<string, string> = {};
  async function readOwners() {
    try {
      owners = await invoke("lock_owners", { expected: root });
    } catch {
      owners = {};
      detail = "Could not refresh reservations.";
    }
  }
  let lastTip = "",
    lastNotice = "";
  let warning = "",
    issue = "",
    detail = "",
    attempt = 0;
  let panel: HTMLDialogElement;
  let view: "merge" | "locks" | "backups" = "locks";
  let backups: Backup[] = [],
    plan: Plan | null = null;
  let choices = new Map<string, string>(),
    idx = 0;
  let loaded = 0;
  $: if (generation !== loaded) {
    loaded = generation;
    load(false);
  }
  $: divergence = !!state?.incoming && !!state?.outgoing;
  $: path = plan?.conflicts[idx] ?? "";
  $: images = path ? previews(path) : [];
  async function previews(p: string) {
    if (
      !/\.(png|jpe?g|webp|bmp|gif|txt|md|ini|json|toml|ya?ml|csv|xml|gd|cs|rs|cpp|h|js|ts|py)$/i.test(
        p,
      )
    )
      return [];
    return Promise.all(
      [true, false].map((mine) =>
        invoke<string>("side_image", { mine, path: p }).catch(() => ""),
      ),
    );
  }
  let copyMessage = "";
  async function exportSide(mine: boolean) {
    working = true;
    issue = copyMessage = "";
    try {
      if (await invoke<boolean>("export_side", { path, mine }))
        copyMessage = "Saved a separate copy.";
    } catch (e) {
      issue = String(e);
    } finally {
      working = false;
    }
  }
  export async function load(fresh: boolean) {
    const id = ++attempt;
    checking = true;
    try {
      let next = await invoke<Sync>("sync_status", { fresh });
      if (id !== attempt) return;
      if ($polling && next.pending && !fresh && !state?.pending)
        next = await invoke<Sync>("sync_status", { fresh: true });
      if (id !== attempt) return;
      if (
        next.automatic &&
        !working &&
        !document.querySelector("dialog[open]")
      ) {
        try {
          const notices = await invoke<string[]>("reserve_edits", {
            expected: root,
            workspace,
          });
          if (id !== attempt) return;
          if (fresh || notices.length || !state?.automatic) await readOwners();
          if (notices.length) {
            next.held = (
              await invoke<Sync>("sync_status", { fresh: false })
            ).held;
            detail = notices.join(" · ");
            if (detail !== lastNotice) notify("reservation");
            lastNotice = detail;
          }
        } catch (e) {
          detail = "Automatic reservation failed. " + String(e);
        }
      }
      if (id !== attempt) return;
      if (next.online) {
        if (next.incoming && lastTip !== next.tip) notify("incoming");
        lastTip = next.tip;
      }
      if (!next.automatic) owners = {};
      state = next;
      warning = next.message;
    } catch (e) {
      if (id === attempt) {
        warning = String(e);
        state = null;
      }
    } finally {
      if (id === attempt) checking = false;
    }
  }
  onMount(() => {
    const timer = setInterval(() => {
      if (
        !disabled &&
        !checking &&
        !working &&
        !document.querySelector("dialog[open]") &&
        $polling
      )
        load(true);
    }, 90000);
    return () => {
      clearInterval(timer);
      attempt++;
    };
  });
  async function show(which: typeof view) {
    copyMessage = "";
    view = which;
    issue = "";
    plan = null;
    choices = new Map();
    idx = 0;
    panel.showModal();
    working = true;
    try {
      if (view === "backups") backups = await invoke("backup_list");
      if (view === "merge") plan = await invoke("comparison", { branch, head });
    } catch (e) {
      issue = String(e);
    } finally {
      working = false;
    }
  }
  async function apply(id = "") {
    working = true;
    issue = "";
    try {
      if (view === "locks") {
        await invoke("automatic", { on: !state?.automatic });
        detail = "";
      } else if (view === "backups") {
        if (!(await invoke<boolean>("backup_copy", { id }))) return;
        feedback("Recovered a separate copy.");
      } else {
        feedback(
          await invoke<string>("resolve", {
            choices: Object.fromEntries(choices),
          }),
        );
      }
      panel.close();
      working = false;
      if (view === "locks") await load(false);
      else await refresh();
    } catch (e) {
      issue = String(e);
    } finally {
      working = false;
    }
  }
</script>

<div class="studio">
  <div class="strip">
    <button
      title="Git fetch · Check server status without changing working files"
      class="sync"
      disabled={checking || disabled}
      on:click={() => load(true)}
    >
      {#if checking}<RefreshCw size={15} class="spin" />Checking…
      {:else if state?.online}<Cloud size={16} />{expert
          ? "Fetch"
          : "Check for updates"}
      {:else}<CloudOff size={16} />{expert ? "Fetch" : "Check for updates"}{/if}
    </button>
    <div class="summary" role="status">
      {#if state?.incoming != null && state.outgoing != null}
        {#if state.incoming}<span
            ><ArrowDown size={15} />{state.incoming} team {state.incoming === 1
              ? "version"
              : "versions"} to download</span
          >{/if}
        {#if state.outgoing}<span
            ><ArrowUp size={15} />{state.outgoing} local {state.outgoing === 1
              ? "version"
              : "versions"} to upload</span
          >{/if}
        {#if !state.incoming && !state.outgoing}<span
            ><Check size={15} />{state.online
              ? "Saved versions match the server"
              : "No differences at last check"}</span
          >{/if}
        {#if !state.online}<small>Last known server status</small>{/if}
      {:else if !checking && !warning}<span
          >Check the server to see what’s changed</span
        >{/if}
    </div>
    <div class="space"></div>
    <button
      title="Git LFS lock and unlock"
      class:on={state?.automatic}
      disabled={disabled || checking}
      on:click={() => show("locks")}
      ><Lock size={15} />Auto-lock {state?.automatic ? "on" : "off"}</button
    >
    <button {disabled} on:click={() => show("backups")}
      ><ArchiveRestore size={16} />Backups</button
    >
  </div>
  {#if divergence || state?.pending || warning || detail}
    <div class="info" role="status">
      <span
        >{state?.pending ? "Upload unverified. " : ""}{divergence
          ? "You and the team both saved changes. "
          : ""}{warning}
        {detail}</span
      >
      {#if divergence}<button
          disabled={disabled || checking}
          title="Git merge · Compare both branches"
          on:click={() => show("merge")}
          ><GitMerge size={15} />{expert ? "Merge" : "Compare versions"}</button
        >{/if}
      {#if warning || detail}<button
          aria-label="Dismiss sync message"
          on:click={() => {
            detail = "";
            warning = "";
          }}><X size={14} /></button
        >{/if}
    </div>
  {/if}
</div>
<dialog
  class:wide={view === "merge"}
  bind:this={panel}
  aria-labelledby="studio-title"
  on:cancel={(e) => {
    if (working) e.preventDefault();
  }}
>
  <DialogHeading
    context={branch}
    icon={view === "merge"
      ? GitMerge
      : view === "locks"
        ? Lock
        : ArchiveRestore}
    id="studio-title"
    disabled={working}
    close={() => panel.close()}
  >
    {view === "merge"
      ? "Combine versions"
      : view === "locks"
        ? "Automatic reservations"
        : "Recover previous edits"}
  </DialogHeading>
  {#if working}
    <p>Checking files…</p>
    <progress aria-label="Working"></progress>
  {:else if view === "locks"}
    <p>
      When KalaSetu detects edits to a tracked image, scene, model or audio
      file, it can reserve the file for you. Availability depends on your
      server. Another artist may already be editing when the request arrives.
    </p>
    <p>
      Automatic reservations are released once the changes are verified on the
      server and the file has no newer local edits. Manual locks stay yours
      until you release them.
    </p>
    <button class="secondary" on:click={readOwners}
      ><RefreshCw size={15} />Check team reservations</button
    >
    {#if Object.keys(owners).length}<h4>Reserved files</h4>
      <FileBrowser
        files={Object.entries(owners).map(([path, owner]) => ({
          path,
          status: "Reserved · " + owner,
        }))}
      />{/if}
    {#if state?.held.length}<h4>Automatic reservations</h4>
      <FileBrowser
        live
        {generation}
        files={state.held.map((path) => ({
          ...files.find((f) => f.path === path),
          path,
          status: "Reserved",
        }))}
      />{/if}
  {:else if view === "backups"}
    <p>Backups stay in this local checkout. Recover a copy under a new name.</p>
    <div class="review">
      {#if backups.length}
        <FileBrowser
          files={backups.map((b) => ({
            ...b,
            status: "Backup",
            modified: b.created * 1000000,
          }))}
          actionLabel="Recover copy"
          action={(f) => apply(f.id)}
        />
      {:else}<p>No backup copies yet.</p>{/if}
    </div>
  {:else if plan}
    <p>
      Both originals stay in History. Only your local project changes. Upload
      the combined version when ready.
    </p>
    <details>
      <summary
        >{plan.incoming.length} incoming version{plan.incoming.length === 1
          ? ""
          : "s"}</summary
      >
      <div class="review">
        {#each plan.incoming as v}<div class="path">{v}</div>{/each}
      </div>
    </details>
    {#if path}
      <div class="step">
        <button disabled={!idx} on:click={() => idx--}>Previous</button><b
          >{idx + 1} of {plan.conflicts.length}</b
        ><button
          disabled={idx + 1 === plan.conflicts.length}
          on:click={() => idx++}>Next</button
        >
      </div>
      <h3>{path}</h3>
      <div class="sides">
        {#each ["mine", "team"] as side, i}
          <button
            class:chosen={choices.get(path) === side}
            on:click={() => {
              choices = new Map(choices).set(path, side);
            }}
          >
            {#await images}<p>Loading…</p>{:then pair}
              {#if pair[i]?.startsWith("text:")}<pre>{pair[i].slice(
                    5,
                  )}</pre>{:else if pair[i]}<img
                  src={pair[i]}
                  alt={side}
                />{:else}<File size={32} /><small>Preview unavailable</small
                >{/if}
            {/await}
            <small>{(i === 0 ? plan.head : plan.remote).slice(0, 9)}</small>
            <strong
              >{#if choices.get(path) === side}<Check size={16} />{/if}{i === 0
                ? "Use my file"
                : "Use team file"}</strong
            >
          </button>
        {/each}
      </div>
      <div class="step">
        <button class="secondary" on:click={() => exportSide(true)}
          >Save my copy</button
        ><button class="secondary" on:click={() => exportSide(false)}
          >Save team copy</button
        >
      </div>
      {#if copyMessage}<p>{copyMessage}</p>{/if}
    {:else}<p>The changes affect separate files and can be combined.</p>{/if}
  {/if}
  {#if issue}<p class="problem" role="alert">{issue}</p>{/if}
  <div class="actions">
    <button disabled={working} on:click={() => panel.close()}
      ><X size={16} />Close</button
    >
    {#if view === "locks"}<button
        class="primary"
        disabled={working}
        on:click={() => apply()}
        ><Lock size={16} />{state?.automatic
          ? "Turn off"
          : "Enable for this project"}</button
      >
    {:else if view === "merge" && plan}<button
        class="primary"
        disabled={working || choices.size !== plan.conflicts.length}
        title="Git merge · Create a local merge commit"
        on:click={() => apply()}
        ><GitMerge size={16} />{expert
          ? "Merge locally"
          : "Combine locally"}</button
      >{/if}
  </div>
</dialog>

<style>
  .studio {
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    align-items: center;
  }
  .strip,
  .strip span,
  .info,
  .step,
  .sides strong {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .strip,
  .info {
    padding: 6px 18px;
    font-size: 13px;
    flex-wrap: wrap;
  }
  .strip span {
    color: var(--muted);
    margin: 0 5px;
  }
  .strip button,
  .info button {
    font-size: 13px;
    gap: 6px;
    padding: 8px;
  }
  .strip .sync {
    color: var(--gold);
  }
  .strip .on {
    color: var(--positive);
  }
  .space {
    flex: 1;
  }
  .info {
    background: var(--alert-bg);
    color: var(--alert);
    max-height: 86px;
    overflow: auto;
    overflow-wrap: anywhere;
  }
  .info span {
    flex: 1;
    min-width: 150px;
  }
  .info button {
    border: 1px solid var(--line);
  }
  .wide {
    width: min(730px, 91vw);
  }
  .sides {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
    margin: 18px 0;
  }
  .sides button {
    min-width: 0;
    background: var(--base);
    min-height: 145px;
    flex-direction: column;
    justify-content: center;
    border: 2px solid var(--line);
  }
  pre {
    width: 100%;
    height: 23vh;
    overflow: auto;
    text-align: left;
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .sides button.chosen {
    border-color: var(--gold);
    color: var(--gold);
  }
  .sides img {
    width: 100%;
    height: 23vh;
    object-fit: contain;
  }
  .step {
    justify-content: space-between;
    padding: 10px 0;
  }
  summary {
    cursor: pointer;
    color: var(--gold);
  }
  dialog p,
  details {
    margin: 14px 0;
  }
</style>
