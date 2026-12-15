<script lang="ts">
  import { report } from "./activity";
  import { Check } from "@lucide/svelte";
  const choices = [
    ["pearl", "Pearl"],
    ["midnight", "Midnight"],
    ["tplusplus", "TPlusPlus"],
  ] as const;
  export let compact = false;
  let theme = document.documentElement.dataset.theme ?? "pearl";
  function pick(value: string) {
    report("Change theme to " + value);
    theme = value;
    document.documentElement.dataset.theme = value;
    try {
      localStorage.setItem("kalasetu.theme", value);
    } catch {
      /* This session can still change colors. */
    }
  }
</script>

<div class="themes" class:compact role="group" aria-label="Theme">
  {#each choices as [key, label]}
    <button
      class={key}
      aria-label={label + " theme"}
      title={label + " theme"}
      aria-pressed={theme === key}
      on:click={() => pick(key)}
    >
      <span
        >{#if theme === key}<Check size={13} strokeWidth={3} />{/if}</span
      >
      {#if !compact}{label}{/if}
    </button>
  {/each}
</div>

<style>
  .themes {
    display: flex;
    align-items: center;
    gap: 2px;
    border-radius: 40px;
    border: 1px solid var(--rim);
    background: var(--tint);
    padding: 4px;
    box-shadow: inset 0 1px 4px #17163618;
  }
  button {
    flex: 1;
    justify-content: center;
    gap: 7px;
    padding: 8px 13px;
    border-radius: 24px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  button[aria-pressed="true"] {
    background: var(--raised);
    box-shadow:
      var(--shine),
      0 3px 8px #18163922;
    color: var(--ink);
  }
  span {
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: linear-gradient(130deg, #aa83ff, #5435cb);
    color: white;
    box-shadow:
      inset 0 1px 3px #fff9,
      0 0 0 1px #0002;
  }
  .midnight span {
    background: linear-gradient(140deg, #2bded8, #13274e 80%);
  }
  .tplusplus span {
    background: linear-gradient(130deg, #ffdc22 51%, #ec1c24 52%);
    color: black;
  }
  .compact {
    margin: 4px 6px;
  }
  .compact button {
    padding: 6px;
  }
</style>
