<script lang="ts">
  import { FolderGit2, X } from "@lucide/svelte";
  export let paths: string[];
  export let current = "";
  export let disabled: boolean;
  export let open: (root: string) => void;
  export let forget: (root: string) => void;
</script>

<div class="recent-list">
  {#each paths as root (root)}
    {@const name = root.split(/[\\/]/).pop() || root}
    <div class="project-card" class:current={current === root}>
      <button
        class="open-recent"
        title={root}
        disabled={disabled || root === current}
        on:click={() => open(root)}
      >
        <span class="folder"><FolderGit2 size={21} /></span>
        <span class="location"
          ><strong>{name}</strong><small dir="auto">{root}</small></span
        >
        {#if current === root}<span class="badge">Open</span>{/if}
      </button>
      {#if current !== root}
        <button
          class="forget"
          {disabled}
          title="Remove shortcut only"
          aria-label={"Remove " + root + " from recent projects"}
          on:click={() => forget(root)}><X size={16} /></button
        >
      {/if}
    </div>
  {:else}
    <p>Open a project to see it here.</p>
  {/each}
</div>

<style>
  .recent-list {
    display: grid;
    gap: 8px;
    grid-template-columns: minmax(0, 1fr);
  }
  .project-card {
    display: flex;
    align-items: center;
    border-radius: 19px;
    box-shadow: 0 3px 8px #2015380a;
    background: var(--tint);
    border: 1px solid var(--rim);
    padding-right: 8px;
  }
  .project-card:has(.open-recent:enabled:hover),
  .project-card:focus-within {
    background: var(--raised);
    border-color: var(--gold);
  }
  .open-recent {
    text-align: left;
    min-width: 0;
    flex: 1;
    padding: 11px 14px;
    gap: 14px;
  }
  .open-recent:hover {
    background: transparent;
  }
  .folder {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 9px;
    flex: none;
    background: var(--focus);
    color: var(--gold);
  }
  .location {
    min-width: 0;
    flex: 1;
  }
  strong,
  small {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  strong {
    font-size: 16px;
    font-weight: 600;
  }
  small {
    font-size: 12px;
    margin-top: 2px;
    font-weight: 400;
  }
  .forget {
    color: var(--muted);
  }
  .forget:hover {
    background: var(--hover);
    color: var(--ink);
  }
  .current .open-recent {
    cursor: default;
    opacity: 1;
  }
  .badge {
    font-size: 12px;
    color: var(--gold);
  }
  @media (max-height: 740px) {
    .recent-list {
      gap: 5px;
    }
    .open-recent {
      padding: 6px 10px;
    }
    strong {
      font-size: 14px;
    }
  }
</style>
