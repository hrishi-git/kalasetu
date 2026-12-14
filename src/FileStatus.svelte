<script lang="ts">
  import {
    CircleCheck,
    FilePlus2,
    Pencil,
    Trash2,
    ArrowRightLeft,
    TriangleAlert,
    FileQuestion,
    ArchiveRestore,
    Lock,
    File,
  } from "@lucide/svelte";
  export let status: string;
  export let staged = false;
  const icons: Record<string, typeof File> = {
    Unchanged: CircleCheck,
    Modified: Pencil,
    New: FileQuestion,
    Added: FilePlus2,
    Deleted: Trash2,
    Renamed: ArrowRightLeft,
    Conflict: TriangleAlert,
    Backup: ArchiveRestore,
    Reserved: Lock,
  };
</script>

<span
  class={"tag " + status}
  title={status === "New"
    ? "Untracked by Git"
    : status === "Unchanged"
      ? "Tracked · no local changes"
      : status}
>
  <svelte:component this={icons[status] ?? File} size={13} />{status === "New"
    ? "Untracked"
    : status === "Unchanged"
      ? "Tracked"
      : status}{staged ? " · Staged" : ""}
</span>

<style>
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 500;
  }
  .Unchanged {
    color: #9ed5bd;
    background: #20302b;
  }
</style>
