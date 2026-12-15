<script lang="ts">
  import { History, Download, RotateCcw } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke, report } from "./activity";
  import { basename } from "./files";
  import { isImage } from "./media";
  export let head: string;
  export let refreshed: () => void;
  type Version = {
    id: string;
    path: string;
    title: string;
    date: string;
    author: string;
    deleted: boolean;
  };
  let dialog: HTMLDialogElement,
    path = "",
    rows: Version[] = [],
    selected = "",
    against = "",
    mode = "Preview",
    split = 50,
    error = "",
    message = "",
    busy = false,
    token: string | null = null;
  let session = 0,
    left = "",
    right = "",
    loading = false,
    request = 0,
    thumbs: Record<string, string> = {};
  // Retain only the most recent comparison pair while the dialog is open.
  let cache = new Map<string, Promise<string>>();
  const modes = ["Preview", "Slider", "Side by side", "Difference"];
  $: version = rows.find((r) => r.id === selected);
  $: comparison = rows.find((r) => r.id === against);
  $: if (selected) show(selected, against, mode, path);
  async function picture(file: string, id: string, small = false) {
    if (!isImage(file)) return "";
    if (small)
      return invoke<string>("version_image", { path: file, id, small });
    const existing = cache.get(id);
    if (existing) return existing;
    const image = id
      ? invoke<string>("version_image", { path: file, id, small })
      : invoke<string>("preview", { path: file, small });
    if (cache.size >= 2) cache.delete(cache.keys().next().value!);
    cache.set(id, image);
    try {
      return await image;
    } catch (e) {
      if (cache.get(id) === image) cache.delete(id);
      throw e;
    }
  }
  async function show(id: string, other: string, view: string, file: string) {
    const seq = ++request;
    loading = true;
    left = right = "";
    const pair = await Promise.all([
      picture(file, id).catch(() => ""),
      view === "Preview" ? "" : picture(file, other).catch(() => ""),
    ]);
    if (seq !== request) return;
    [left, right] = pair;
    loading = false;
  }
  export async function open(file: string) {
    const seq = ++session;
    cache.clear();
    path = file;
    rows = [];
    thumbs = {};
    selected = against = error = message = "";
    mode = "Preview";
    token = null;
    busy = true;
    dialog.showModal();
    try {
      const data = await invoke<Version[]>("file_versions", { path: file });
      if (seq !== session) return;
      rows = data;
      selected = rows.find((v) => !v.deleted)?.id ?? "";
      if (isImage(file)) void thumbnails(seq, file, data);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  async function thumbnails(seq: number, file: string, data: Version[]) {
    for (const v of data.filter((r) => !r.deleted).slice(0, 12)) {
      if (seq !== session) return;
      const url = await picture(file, v.id, true).catch(() => "");
      if (seq === session && url) thumbs[v.id] = url;
    }
  }
  async function run(op: string) {
    if (!version) return;
    busy = true;
    error = message = "";
    try {
      if (op === "copy") {
        if (
          await invoke<boolean>("restore", { id: selected, path: version.path })
        )
          message = "Copy saved.";
      } else if (token === null) {
        token = await invoke<string>("restore_token", { head, path });
      } else {
        await invoke("recover_version", {
          head,
          path,
          id: selected,
          expected: token,
        });
        dialog.close();
        refreshed();
      }
    } catch (e) {
      error = String(e);
      token = null;
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="timeline"
  on:close={() => {
    cache.clear();
    session++;
    request++;
    selected = left = right = "";
    thumbs = {};
  }}
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <DialogHeading
    id="timeline"
    icon={History}
    disabled={busy}
    context={path}
    close={() => dialog.close()}>File history</DialogHeading
  >
  {#if rows.length}
    <div class="layout">
      <div class="versions">
        {#each rows as v}
          <button
            disabled={busy || v.deleted || token !== null}
            class:active={selected === v.id}
            aria-pressed={selected === v.id}
            on:click={() => {
              selected = v.id;
              message = error = "";
              report("Select saved version");
            }}
          >
            {#if thumbs[v.id]}<img src={thumbs[v.id]} alt="" />{/if}
            <span
              >{v.deleted ? "Deleted · " : ""}{v.title}<small
                >{v.author} · {new Date(v.date).toLocaleString()}</small
              >{#if v.path !== path}<small>{v.path}</small>{/if}</span
            ></button
          >
        {/each}
      </div>
      <div class="compare">
        {#if isImage(path)}
          <div class="modes">
            {#each modes as m}<button
                class:active={mode === m}
                aria-pressed={mode === m}
                on:click={() => {
                  mode = m;
                  report("Comparison · " + m);
                }}>{m}</button
              >{/each}
          </div>
          {#if mode !== "Preview"}
            <label
              >Compare with <select bind:value={against}
                ><option value="">Working file</option
                >{#each rows.filter((v) => !v.deleted) as v}<option value={v.id}
                    >{v.title} · {v.id.slice(0, 7)}</option
                  >{/each}</select
              ></label
            >
          {/if}
          <div class="stage" class:pair={mode === "Side by side"}>
            {#if loading}<span>Loading preview…</span>
            {:else if !left || (mode !== "Preview" && !right)}<span
                >Preview unavailable. Try another version or save a copy.</span
              >
            {:else}
              <img src={left} alt="Selected version" />
              {#if right}<img
                  src={right}
                  alt="Comparison version"
                  class:difference={mode === "Difference"}
                  style:clip-path={mode === "Slider"
                    ? "inset(0 0 0 " + split + "%)"
                    : "none"}
                />{/if}
              {#if mode === "Slider"}<i style:left={split + "%"}></i>{/if}
            {/if}
          </div>
          {#if mode === "Slider"}<input
              aria-label="Reveal selected version"
              type="range"
              min="0"
              max="100"
              bind:value={split}
            />{/if}
          <small
            >{version?.title}{mode !== "Preview"
              ? " / " + (comparison?.title ?? "Working file")
              : ""}</small
          >
          {#if mode === "Difference"}<small
              >Black means matching preview pixels. Brighter areas show
              differences.</small
            >{/if}
        {:else}<h3>{basename(path)}</h3>
          <p>{version?.title}</p>
          <p>
            Save a separate copy to inspect this file in its usual app.
          </p>{/if}
      </div>
    </div>
  {:else if !error}<p>
      {busy ? "Reading file history…" : "No saved versions for this file yet."}
    </p>{/if}
  {#if error}<p role="alert" class="problem">{error}</p>{/if}
  {#if message}<p role="status">{message}</p>{/if}
  {#if token !== null}<p class="saved">
      Replace the working file with “{version?.title}”? Any existing file will
      be backed up first. This creates a local edit.
    </p>{/if}
  {#if version}<div class="actions">
      {#if token !== null}<button
          disabled={busy}
          on:click={() => (token = null)}>Cancel</button
        >
      {:else}<button
          disabled={busy}
          class="secondary"
          on:click={() => run("copy")}><Download size={16} />Save a copy</button
        >{/if}
      <button class="primary" disabled={busy} on:click={() => run("recover")}
        ><RotateCcw size={16} />{token !== null
          ? "Confirm replacement"
          : "Restore version"}</button
      >
    </div>{/if}
</dialog>

<style>
  dialog {
    width: min(1080px, 95vw);
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(230px, 32%) minmax(0, 1fr);
    gap: 18px;
  }
  .versions {
    max-height: 52vh;
    overflow: auto;
  }
  .versions button {
    display: flex;
    gap: 10px;
    width: 100%;
    text-align: left;
    overflow-wrap: anywhere;
    border-radius: 12px;
    padding: 12px;
  }
  .versions img {
    width: 44px;
    height: 44px;
    object-fit: contain;
  }
  small {
    display: block;
    margin-top: 5px;
    font-size: 12px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .modes {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .modes button {
    padding: 7px 10px;
  }
  .stage {
    position: relative;
    isolation: isolate;
    display: grid;
    place-items: center;
    height: 32vh;
    color: white;
    background: #202127;
    border-radius: 12px;
    overflow: hidden;
    margin: 10px 0;
  }
  .stage span {
    padding: 16px;
  }
  .stage img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    background: #202127;
  }
  .pair {
    grid-template-columns: 1fr 1fr;
    grid-template-rows: minmax(0, 1fr);
  }
  .pair img {
    position: static;
  }
  .difference {
    mix-blend-mode: difference;
  }
  i {
    position: absolute;
    height: 100%;
    border-left: 2px solid white;
    box-shadow: 1px 0 2px black;
  }
  label {
    display: flex;
    gap: 10px;
    align-items: center;
    margin-top: 6px;
    padding: 3px 10px;
  }
  select {
    min-width: 0;
    flex: 1;
  }
  input {
    width: 100%;
    accent-color: var(--gold);
  }
</style>
