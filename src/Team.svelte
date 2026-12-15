<script lang="ts">
  import { Radio, RefreshCw } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  import FileBrowser from "./FileBrowser.svelte";
  import { invoke } from "./activity";
  import type { Entry } from "./files";
  export let branch: string;
  export let refresh: () => Promise<void>;
  type Version = { id: string; author: string; date: string; title: string };
  let dialog: HTMLDialogElement,
    rows: Version[] = [],
    selected = "",
    error = "",
    busy = false;
  let details: Promise<Entry[]> = Promise.resolve([]);
  $: if (selected) details = invoke<Entry[]>("revision", { id: selected });
  export async function open(fresh = false) {
    if (!dialog.open) dialog.showModal();
    error = selected = "";
    rows = [];
    busy = true;
    try {
      if (fresh) await refresh();
      rows = await invoke<Version[]>("team_versions");
      selected = rows[0]?.id ?? "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="team-title">
  <DialogHeading
    id="team-title"
    context={branch}
    icon={Radio}
    close={() => dialog.close()}>Team activity</DialogHeading
  >
  <div class="line">
    <small>Latest 40 versions on the last known server branch</small><button
      class="secondary"
      disabled={busy}
      on:click={() => open(true)}
      ><RefreshCw size={15} />Check for updates</button
    >
  </div>
  {#if busy}<p role="status">Loading team versions…</p>{:else if error}<p
      role="alert"
    >
      {error}
    </p>
  {:else if rows.length}
    <div class="columns">
      <div>
        {#each rows as v}<button
            class:active={selected === v.id}
            aria-pressed={selected === v.id}
            on:click={() => (selected = v.id)}
            ><strong>{v.title}</strong><small
              >{v.author} · {new Date(v.date).toLocaleString()}</small
            ></button
          >{/each}
      </div>
      <div>
        {#await details}<p>Reading changes…</p>{:then files}<FileBrowser
            {files}
          />{:catch e}<p role="alert">{e}</p>{/await}
      </div>
    </div>
  {:else}<p>No shared versions yet.</p>{/if}
</dialog>

<style>
  dialog {
    width: min(1060px, 94vw);
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 14px 0;
  }
  .columns {
    display: grid;
    grid-template-columns: 34% minmax(0, 1fr);
    gap: 16px;
  }
  .columns > div {
    max-height: 55vh;
    overflow: auto;
  }
  .columns button {
    width: 100%;
    display: block;
    text-align: left;
    padding: 12px;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--muted);
    margin-top: 4px;
  }
</style>
