<script lang="ts">
  import { Library, MessageSquare, Lock, Users } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  import FileBrowser from "./FileBrowser.svelte";
  import Preview from "./Preview.svelte";
  import { basename, type Entry } from "./files";
  import { invoke } from "./activity";
  export let root: string;
  export let generation: number;
  export let files: Entry[];
  export let refresh: () => void;
  type Note = {
    path: string;
    tags: string[];
    collections: string[];
    author: string;
    comment: string;
    decision: string;
    time: number;
    blob: string;
    shared: boolean;
  };
  type Catalog = {
    notes: Note[];
    blobs: Record<string, string>;
    author: string;
    skipped: number;
  };
  const decisions = ["In review", "Changes requested", "Approved"];
  let dialog: HTMLDialogElement,
    data: Catalog = { notes: [], blobs: {}, author: "", skipped: 0 };
  let selected = "",
    query = "",
    tag = "",
    group = "",
    state = "",
    tags = "",
    groups = "",
    decision = "",
    comment = "",
    shared = false,
    busy = false,
    dirty = false,
    changed = false,
    error = "",
    notice = "";
  const unique = (a: string[]) =>
    [...new Set(a)].sort((a, b) => a.localeCompare(b));
  const parse = (text: string) =>
    unique(
      text
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean),
    );
  function index(c: Catalog) {
    const result = new Map<string, Note[]>();
    for (const n of c.notes) {
      const rows = result.get(n.path) ?? [];
      rows.push(n);
      result.set(n.path, rows);
    }
    return result;
  }
  $: byPath = index(data);
  $: latest = [...byPath.values()].map((rows) => rows[0]);
  $: allTags = unique(latest.flatMap((n) => n.tags));
  $: collections = unique(latest.flatMap((n) => n.collections));
  function verdict(path: string, c: Catalog, notes?: Note[]) {
    return (
      notes?.find((n) => n.blob && n.blob === c.blobs[path] && n.decision)
        ?.decision ?? "No review"
    );
  }
  $: visible = files.filter((f) => {
    if (f.status === "Deleted" || f.path.startsWith(".kalasetu/")) return false;
    const notes = byPath.get(f.path),
      last = notes?.[0];
    return (
      (!tag || last?.tags.includes(tag)) &&
      (!group || last?.collections.includes(group)) &&
      (!state || verdict(f.path, data, notes) === state) &&
      [f.path, ...(last?.tags ?? []), ...(last?.collections ?? [])]
        .join(" ")
        .toLowerCase()
        .includes(query.trim().toLowerCase())
    );
  });
  $: history = byPath.get(selected) ?? [];
  $: blob = Object.hasOwn(data.blobs, selected) ? data.blobs[selected] : "";
  function pick(path: string) {
    selected = path;
    const last = data.notes.find((n) => n.path === path);
    tags = last?.tags.join(", ") ?? "";
    groups = last?.collections.join(", ") ?? "";
    shared = dirty = false;
    error = notice = comment = decision = "";
  }
  export async function open(path = "") {
    changed = false;
    pick("");
    query = group = state = tag = "";
    dialog.showModal();
    busy = true;
    try {
      data = await invoke("library", { expected: root, shared: false });
      pick(path);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  async function save() {
    busy = true;
    error = notice = "";
    try {
      const publish = shared;
      data = await invoke("library", {
        expected: root,
        shared,
        entry: {
          path: selected,
          blob,
          tags: parse(tags),
          collections: parse(groups),
          decision,
          comment: comment.trim(),
        },
      });
      changed ||= publish;
      pick(selected);
      notice = publish
        ? "Added to Changes. Save and upload the review file to share it."
        : "Saved privately in this checkout.";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="assets-heading"
  on:cancel={(e) => {
    if (busy || dirty) e.preventDefault();
  }}
  on:close={() => {
    if (changed) refresh();
  }}
>
  <DialogHeading
    id="assets-heading"
    icon={Library}
    disabled={busy || dirty}
    close={() => dialog.close()}>Asset library</DialogHeading
  >
  <div class="filters">
    <input
      type="search"
      placeholder="Find files, tags or collections"
      aria-label="Search assets"
      bind:value={query}
    />
    <select aria-label="Collection" bind:value={group}
      ><option value="">All collections</option>{#each collections as g}<option
          >{g}</option
        >{/each}</select
    >
    <select aria-label="Tag" bind:value={tag}
      ><option value="">All tags</option>{#each allTags as t}<option>{t}</option
        >{/each}</select
    >
    <select aria-label="Review status" bind:value={state}
      ><option value="">Any review status</option
      >{#each [...decisions, "No review"] as d}<option>{d}</option
        >{/each}</select
    >
  </div>
  {#if data.skipped}<small>{data.skipped} unreadable reviews skipped.</small
    >{/if}
  <div class="layout">
    <div class="assets">
      {#if visible.length}<FileBrowser
          files={visible}
          {generation}
          live
          disabled={busy || dirty}
          action={(f) => pick(f.path)}
        />{:else}<p>No matching files.</p>{/if}
    </div>
    <div class="editor">
      {#if selected}
        <strong title={selected}>{basename(selected)}</strong>
        <small>{selected} · {verdict(selected, data, history)}</small>
        <Preview path={selected} {generation} />
        <form on:submit|preventDefault={save} on:input={() => (dirty = true)}>
          <fieldset disabled={busy}>
            <label
              >Tags<input
                bind:value={tags}
                list="tags"
                placeholder="sky, exterior"
              /></label
            >
            <datalist id="tags"
              >{#each allTags as t}<option value={t}></option>{/each}</datalist
            >
            <label
              >Collections<input
                bind:value={groups}
                list="collections"
                placeholder="Reel, Act 1"
              /></label
            >
            <datalist id="collections"
              >{#each collections as t}<option value={t}
                ></option>{/each}</datalist
            >
            <small>Separate names with commas.</small>
            {#if blob}<label
                >Review decision<select bind:value={decision}
                  ><option value="">Keep current status</option
                  >{#each decisions as d}<option>{d}</option>{/each}</select
                ></label
              >
            {:else}<small
                >Save this file as a version to request review or approve it.</small
              >{/if}
            <textarea
              aria-label="Comment"
              placeholder="Write a comment…"
              maxlength="1000"
              bind:value={comment}
            ></textarea>
            {#if blob}<label class="share"
                ><input type="checkbox" bind:checked={shared} />Add to project</label
              >{/if}
            <small
              >{shared
                ? "Adds the tags, collections, decision, comment and your name to a new .kalasetu/reviews file."
                : "Private to this checkout."} · {data.author}</small
            >
            <div class="actions">
              {#if dirty}<button type="button" on:click={() => pick(selected)}
                  >Discard draft</button
                >{/if}
              <button class="primary" disabled={!dirty}
                >{#if shared}<Users size={15} />Add review{:else}<Lock
                    size={15}
                  />Save privately{/if}</button
              >
            </div>
          </fieldset>
        </form>
        {#if notice}<p role="status">{notice}</p>{/if}
        {#each history as n}
          <div class="note">
            <strong><MessageSquare size={14} /> {n.author}</strong>
            <small
              >{new Date(n.time).toLocaleString()} · {n.shared
                ? "Project"
                : "Private"} · {n.blob
                ? n.blob === blob
                  ? "Current version"
                  : "Earlier version"
                : "Draft"}</small
            >
            {#if n.decision}<b>{n.decision}</b>{/if}
            {#if n.comment}<p>{n.comment}</p>{:else if !n.decision}<small
                >Updated tags and collections</small
              >{/if}
          </div>
        {/each}
      {:else}<h3>Choose a file</h3>
        <p>
          Organize assets with tags and collections, leave comments or request a
          review.
        </p>{/if}
    </div>
  </div>
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
</dialog>

<style>
  dialog {
    width: min(1160px, 96vw);
  }
  .filters,
  .layout {
    display: grid;
    gap: 10px;
  }
  .filters {
    grid-template-columns: 1.35fr repeat(3, 1fr);
    margin: 14px 0;
  }
  .filters > * {
    min-width: 0;
  }
  .layout {
    grid-template-columns: minmax(0, 1.55fr) minmax(300px, 1fr);
  }
  .assets,
  .editor {
    overflow: auto;
    height: 58vh;
    padding: 6px;
    min-width: 0;
  }
  .editor {
    background: var(--tint);
    border-radius: 16px;
    padding: 16px;
    overflow-wrap: anywhere;
  }
  .editor :global(.preview) {
    height: 118px;
    margin: 10px 0;
  }
  fieldset {
    margin: 0;
    border: none;
    padding: 0;
    min-width: 0;
  }
  input:not([type="checkbox"]),
  select,
  textarea {
    width: 100%;
    border: 1px solid var(--line);
    color: var(--ink);
    background: var(--field);
    padding: 8px;
    border-radius: 9px;
    font: inherit;
    min-width: 0;
  }
  textarea {
    resize: vertical;
    min-height: 62px;
  }
  label {
    margin: 8px 0;
    padding: 0;
    display: block;
    background: none;
    border: 0;
    color: var(--ink);
  }
  .share {
    display: flex;
    gap: 6px;
  }
  small {
    display: block;
    margin: 4px 0 8px;
  }
  .note {
    border-top: 1px solid var(--line);
    padding-block: 12px;
  }
  .note p {
    white-space: pre-wrap;
  }
</style>
