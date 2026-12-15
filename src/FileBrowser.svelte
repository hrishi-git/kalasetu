<script lang="ts">
  import { report } from "./activity";
  import {
    Blocks,
    Library,
    Star,
    Lock,
    Folder,
    LayoutGrid,
    List,
    ArrowUp,
    ArrowDown,
    Ellipsis,
    History,
    Undo2,
    File,
  } from "@lucide/svelte";
  import Preview from "./Preview.svelte";
  import FileStatus from "./FileStatus.svelte";
  import {
    basename,
    bytes,
    directory,
    extension,
    timestamp,
    folderSort,
    canRevert,
    type Entry,
  } from "./files";
  export let owners: Record<string, string> = {};
  export let pins = new Set<string>();
  export let pin: ((path: string) => void) | undefined = undefined;
  export let files: Entry[];
  export let generation = 0;
  export let live = false;
  export let expert = false;
  export let disabled = false;
  export let selected = new Set<string>();
  export let toggle: ((p: string) => void) | undefined = undefined;
  export let launch: ((path: string) => void) | undefined = undefined;
  export let organize: ((path: string) => void) | undefined = undefined;
  export let history: ((file: string) => void) | undefined = undefined;
  export let undo: ((rows: Entry[]) => void) | undefined = undefined;
  export let all: Entry[] = [];
  export let focused: Entry | undefined = undefined;
  export let action: ((file: Entry) => void) | undefined = undefined;
  export let actionLabel = "";
  export let review = false;
  export let grid = false;
  let sort: "name" | "modified" | "size" = "name",
    desc = false,
    type = "*",
    limit = 60,
    choice = "";
  let menu: HTMLDialogElement, subject: Entry | undefined;
  let x = 0,
    y = 0;
  $: types = [...new Set(files.map((f) => extension(f.path)))].sort();
  $: if (type !== "*" && !types.includes(type)) type = "*";
  $: sorted = folderSort(files, type, sort, desc);
  $: shown = sorted.slice(0, limit);
  $: focused = shown.find((f) => f.path === choice) ?? shown[0];
  $: batch = all.filter((f) => selected.has(f.path));
  $: eligible = batch.filter(canRevert).length;
  $: total = all.filter(canRevert).length;
  function context(e: MouseEvent, f: Entry) {
    if (!undo || disabled) return;
    e.preventDefault();
    choice = f.path;
    subject = f;
    x = Math.max(8, Math.min(e.clientX, window.innerWidth - 285));
    y = Math.max(8, Math.min(e.clientY, window.innerHeight - 480));
    menu.showModal();
  }
  function apply(rows: Entry[]) {
    menu.close();
    undo?.(rows);
  }
  function activate(f: Entry) {
    if (action) action(f);
    else if (toggle && !undo) toggle(f.path);
    else choice = f.path;
  }
</script>

<div class="tools">
  <div class="layouts" role="group" aria-label="File display">
    <button
      title="List view"
      aria-label="List view"
      aria-pressed={!grid}
      on:click={() => {
        grid = false;
        report("List view");
      }}><List size={16} /></button
    >
    <button
      title="Grid view"
      aria-label="Grid view"
      aria-pressed={grid}
      on:click={() => {
        grid = true;
        report("Grid view");
      }}><LayoutGrid size={16} /></button
    >
  </div>
  {#if !review}<select
      aria-label="File type"
      title="Filter by file type"
      bind:value={type}
      on:change={() => {
        limit = 60;
        report("Filter by type");
      }}
    >
      <option value="*">All types</option>
      {#each types as t}<option value={t}>{t ? "." + t : "No extension"}</option
        >{/each}
    </select>{/if}
  <select
    aria-label="Sort by"
    title="Sort inside each folder"
    bind:value={sort}
    on:change={(e) => {
      report("Sort files");
      desc = e.currentTarget.value !== "name";
      limit = 60;
    }}
  >
    <option value="name">Name</option>
    <option value="size">Size</option>
    <option value="modified">{live ? "Modified" : "Date"}</option>
  </select>
  <button
    title={desc
      ? "Descending · switch to ascending"
      : "Ascending · switch to descending"}
    aria-label="Reverse sort"
    on:click={() => {
      desc = !desc;
      report("Reverse sort order");
    }}
    >{#if desc}<ArrowDown size={16} />{:else}<ArrowUp size={16} />{/if}</button
  >
  <small>{sorted.length} {sorted.length === 1 ? "file" : "files"}</small>
</div>
<div class="cards" class:grid>
  {#each shown as f, i (f.id ?? f.path)}
    {#if !i || directory(f.path) !== directory(shown[i - 1].path)}
      <div class="folder">
        <Folder size={15} /><span>{directory(f.path) || "Project root"}</span>
      </div>
    {/if}
    <div
      class="entry"
      class:chosen={!!undo && focused?.path === f.path}
      class:marked={selected.has(f.path)}
    >
      {#if toggle}<input
          type="checkbox"
          aria-label={"Include " + f.path}
          checked={selected.has(f.path)}
          on:change={() => toggle?.(f.path)}
        />{/if}
      <button
        class="asset"
        title={f.path + (actionLabel ? " · " + actionLabel : "")}
        disabled={disabled ||
          (!action && !toggle && !undo) ||
          (actionLabel === "Restore copy" && f.status === "Deleted")}
        on:click={() => {
          report("Select file");
          activate(f);
        }}
        on:contextmenu={(e) => context(e, f)}
      >
        {#if live}<Preview
            small
            path={f.path}
            deleted={f.status === "Deleted"}
            {generation}
          />{:else}<File size={20} />{/if}
        <span class="fileinfo"
          ><strong
            >{#if pins.has(f.path)}<Star size={12} />{/if}{basename(
              f.path,
            )}</strong
          >
          <small>{bytes(f.size)} · {timestamp(f.modified)}</small>
          {#if Object.hasOwn(owners, f.path)}<small
              ><Lock size={12} /> {owners[f.path]}</small
            >{/if}
          {#if actionLabel}<span class="action"
              >{actionLabel === "Restore copy" && f.status === "Deleted"
                ? "Choose an earlier version"
                : actionLabel}</span
            >{/if}</span
        >
        <FileStatus status={f.status} staged={!!f.staged} />
      </button>
      {#if undo}<button
          class="more-actions"
          title="File actions"
          aria-label={"Actions for " + f.path}
          {disabled}
          on:click={(e) => context(e, f)}><Ellipsis size={17} /></button
        >{/if}
    </div>
  {/each}
</div>
{#if limit < sorted.length}<button
    class="secondary more"
    on:click={() => (limit += 60)}
    >Show more files ({sorted.length - limit})</button
  >{/if}
{#if undo}
  <dialog
    class="filemenu"
    bind:this={menu}
    style:left={x + "px"}
    style:top={y + "px"}
    aria-label="File actions"
    on:click={(e) => {
      if (e.target === menu) menu.close();
    }}
    on:keydown={(e) => {
      if (e.key === "Escape") menu.close();
    }}
  >
    {#if subject}
      <div class="menu-title">
        <strong>{basename(subject.path)}</strong><button
          on:click={() => menu.close()}>Close</button
        >
      </div>
      {#if pin}
        <button
          on:click={() => {
            menu.close();
            if (subject) pin?.(subject.path);
          }}
          ><Star size={15} />{pins.has(subject.path)
            ? "Unpin file"
            : "Pin file"}</button
        >
        {#if directory(subject.path)}<button
            on:click={() => {
              menu.close();
              if (subject) pin?.(directory(subject.path));
            }}
            ><Folder size={15} />{pins.has(directory(subject.path))
              ? "Unpin folder"
              : "Pin folder"}</button
          >{/if}
      {/if}
      {#if launch && subject.status !== "Deleted"}<button
          on:click={() => {
            menu.close();
            if (subject) launch?.(subject.path);
          }}><Blocks size={15} />Creative apps</button
        >{/if}
      {#if organize && subject.status !== "Deleted" && !subject.path.startsWith(".kalasetu/")}<button
          on:click={() => {
            menu.close();
            if (subject) organize?.(subject.path);
          }}><Library size={15} />Tags &amp; review</button
        >{/if}
      {#if history}<button
          on:click={() => {
            menu.close();
            if (subject) history?.(subject.path);
          }}><History size={15} />File history</button
        >{/if}
      <button
        title="Git restore · Review local edits before discarding"
        disabled={!canRevert(subject)}
        on:click={() => subject && apply([subject])}
        ><Undo2 size={15} />{expert
          ? "Discard changes"
          : subject.status === "Deleted"
            ? "Undo deletion"
            : "Undo edits"}</button
      >
      {#if !canRevert(subject)}<small
          >Only unstaged tracked edits and deletions can be undone.</small
        >{/if}
      {#if toggle}<button disabled={!eligible} on:click={() => apply(batch)}
          >{expert ? "Discard selected" : "Undo selected edits"} ({eligible})</button
        >
        <button
          disabled={!total}
          title="Across all folders, pages and filters"
          on:click={() => apply(all)}
          >{expert ? "Discard all" : "Undo all edits"} ({total})</button
        >{/if}
    {/if}
  </dialog>
{/if}

<style>
  .tools,
  .entry,
  .asset,
  .folder,
  .menu-title {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .tools {
    padding: 9px 0;
    flex-wrap: wrap;
    border-bottom: 1px solid var(--line);
  }
  .tools select {
    min-width: 64px;
    max-width: 110px;
    flex: 1;
  }
  .tools button {
    padding: 6px;
  }
  .tools small {
    margin-left: auto;
  }
  .folder {
    color: var(--muted);
    font-weight: 600;
    font-size: 12px;
    grid-column: 1/-1;
    padding: 13px 3px 6px;
    overflow-wrap: anywhere;
  }
  .folder :global(svg) {
    color: var(--gold);
  }
  .entry {
    border: 1px solid transparent;
    border-radius: 10px;
    padding: 4px;
    min-width: 0;
    gap: 3px;
  }
  .entry:hover {
    background: var(--hover);
  }
  .entry.chosen {
    border-color: var(--gold);
    background: var(--focus);
  }
  .entry.marked {
    box-shadow: inset 3px 0 var(--gold);
  }
  .asset {
    min-width: 0;
    flex: 1;
    padding: 6px;
    text-align: left;
    flex-wrap: wrap;
    gap: 8px;
  }
  .asset:hover {
    background: transparent;
  }
  .asset:disabled {
    opacity: 1;
    cursor: default;
  }
  .asset :global(.tag) {
    margin-left: auto;
  }
  .fileinfo {
    min-width: 100px;
    flex: 1;
    display: grid;
    gap: 3px;
  }
  .fileinfo strong,
  .menu-title strong {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-weight: 560;
  }
  .fileinfo small {
    font-weight: 400;
    font-size: 11.5px;
  }
  .more-actions {
    padding: 6px;
    color: var(--muted);
  }
  .entry input {
    width: 16px;
    height: 16px;
    flex: none;
    accent-color: var(--gold);
    margin: 4px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(155px, 100%), 1fr));
    gap: 8px;
  }
  .grid .entry {
    position: relative;
    background: var(--panel);
    align-items: stretch;
    flex-direction: column;
  }
  .grid .entry.chosen {
    border-color: var(--gold);
  }
  .grid input,
  .grid .more-actions {
    position: absolute;
    top: 7px;
    z-index: 1;
    background: #16171ce6;
    border-radius: 6px;
  }
  .grid .more-actions {
    right: 8px;
    color: white;
  }
  .grid .asset {
    align-items: flex-start;
    flex-direction: column;
    width: 100%;
  }
  .grid .fileinfo {
    width: 100%;
    min-width: 0;
  }
  .grid .asset :global(.tag) {
    margin-left: 0;
  }
  .grid .asset :global(.preview.small) {
    height: 100px;
    width: 100%;
  }
  .grid .asset :global(img) {
    object-fit: contain;
  }
  .action {
    color: var(--gold);
    font-size: 12px;
  }
  .filemenu {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 8px;
    width: 268px;
    border-radius: 12px;
  }
  .filemenu::backdrop {
    background: #0002;
  }
  .filemenu button {
    width: 100%;
  }
  .filemenu small {
    display: block;
    padding: 0 10px;
  }
  .menu-title {
    justify-content: space-between;
    padding-left: 10px;
    color: var(--muted);
  }
  .menu-title button {
    width: auto;
    font-size: 12px;
  }
  :global(html[data-compact="true"]) .entry,
  :global(html[data-compact="true"]) .asset {
    padding-block: 2px;
    gap: 5px;
  }
  :global(html[data-compact="true"]) .grid {
    grid-template-columns: repeat(auto-fill, minmax(min(132px, 100%), 1fr));
    gap: 4px;
  }
  :global(html[data-compact="true"]) .grid .asset :global(.preview.small) {
    height: 68px;
    width: 100%;
  }
</style>
