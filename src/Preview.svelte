<script lang="ts" module>
  // Limit concurrent decodes, including when the list changes during a scan.
  let active = 0;
  const queue: Array<() => void> = [];
  async function load(path: string, small: boolean, cancelled: () => boolean) {
    if (active >= 2) await new Promise<void>((resolve) => queue.push(resolve));
    else active++;
    try {
      return cancelled()
        ? ""
        : await invoke<string>("preview", { path, small });
    } finally {
      const next = queue.shift();
      if (next) next();
      else active--;
    }
  }
</script>

<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { File, ImageOff, FileMinus2 } from "@lucide/svelte";
  export let path: string;
  export let deleted = false;
  export let small = false;
  export let generation: number;

  let src = "";
  let failed = false;
  let ticket = 0;
  function fetchPreview(
    file: string,
    removed: boolean,
    tiny: boolean,
    _generation: number,
  ) {
    const current = ++ticket;
    src = "";
    failed = false;
    if (removed || !/\.(png|jpe?g|gif|webp|bmp)$/i.test(file)) return;
    load(file, tiny, () => current !== ticket)
      .then((url) => {
        if (current === ticket) src = url;
      })
      .catch(() => {
        if (current === ticket) failed = true;
      });
  }
  import { onDestroy } from "svelte";
  onDestroy(() => ticket++);
  $: fetchPreview(path, deleted, small, generation);
</script>

<div class:small class="preview">
  {#if src}<img {src} alt={small ? "" : path} />
  {:else if deleted}<FileMinus2 size={small ? 19 : 44} />
  {:else if failed}<ImageOff size={small ? 19 : 44} />
  {:else}<File size={small ? 19 : 44} />{/if}
  {#if !small && !src}<span
      >{deleted
        ? "Deleted from disk"
        : failed
          ? "Preview unavailable"
          : path.split(".").pop()?.toUpperCase().slice(0, 12)}</span
    >{/if}
</div>
