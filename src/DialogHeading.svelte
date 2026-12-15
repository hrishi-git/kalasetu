<script lang="ts">
  import { X, Folder } from "@lucide/svelte";
  export let icon: typeof Folder;
  export let id: string;
  export let close: () => void;
  export let disabled = false;
  export let context = "";
</script>

<div class="dialog-heading">
  <span class="symbol"><svelte:component this={icon} size={23} /></span>
  <div>
    {#if context}<small>{context}</small>{/if}
    <h2 {id}><slot /></h2>
  </div>
  <button
    class="dismiss"
    {disabled}
    aria-label="Close dialog"
    title="Close (Esc)"
    on:click={close}><X size={18} /></button
  >
</div>

<style>
  .dialog-heading {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 20px;
    padding-bottom: 18px;
    border-bottom: 1px solid var(--line);
  }
  .symbol,
  .dismiss {
    display: grid;
    place-items: center;
    flex: none;
    border: 1px solid var(--rim);
    box-shadow:
      var(--shine),
      0 4px 10px var(--shade);
  }
  .symbol {
    border-radius: 17px;
    background: var(--primary);
    color: var(--on-primary);
    width: 46px;
    height: 46px;
  }
  .dismiss {
    margin-left: auto;
    border-radius: 50%;
    background: var(--button);
    padding: 8px;
  }
  .dismiss:hover {
    background: var(--raised);
  }
  h2 {
    font-size: 23px;
    line-height: 1.18;
    margin: 0;
    letter-spacing: -0.65px;
  }
  small {
    display: block;
    font-weight: 600;
    font-size: 12px;
    margin-bottom: 3px;
  }
</style>
