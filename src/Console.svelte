<script lang="ts">
  import { ChevronDown, ChevronUp, Terminal, ScrollText } from "@lucide/svelte";
  import { events, verbose, recording, report } from "./activity";
  import { tick } from "svelte";
  export let saveLog: () => void;
  let collapsed = localStorage.getItem("kalasetu.collapsed") === "true";
  let height = Number(localStorage.getItem("kalasetu.consoleHeight")) || 72;
  let output: HTMLDivElement;
  let start = 0;
  function resize(n: number) {
    height = Math.round(Math.min(Math.max(40, n), window.innerHeight * 0.32));
    localStorage.setItem("kalasetu.consoleHeight", String(height));
  }
  $: rows = $events.filter((e) => $verbose || e.important);
  async function follow() {
    const bottom =
      !output ||
      output.scrollHeight - output.scrollTop - output.clientHeight < 24;
    await tick();
    if (output && bottom) output.scrollTop = output.scrollHeight;
  }
  $: if (rows && !collapsed) follow();
</script>

<section aria-label="Activity console">
  {#if !collapsed}
    <button
      class="grip"
      aria-label="Resize console with up and down arrows"
      title="Drag to resize or use arrow keys"
      on:pointerdown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        start = e.clientY + output.clientHeight;
      }}
      on:pointermove={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId))
          resize(start - e.clientY);
      }}
      on:keydown={(e) => {
        if (["ArrowUp", "ArrowDown"].includes(e.key)) {
          e.preventDefault();
          resize(output.clientHeight + (e.key === "ArrowUp" ? 16 : -16));
        }
      }}
    ></button>
  {/if}
  <div class="bar">
    <button
      aria-expanded={!collapsed}
      on:click={() => {
        collapsed = !collapsed;
        localStorage.setItem("kalasetu.collapsed", String(collapsed));
        report(collapsed ? "Hide console" : "Show console");
      }}
      ><Terminal size={15} />Activity {#if collapsed}<ChevronUp
          size={14}
        />{:else}<ChevronDown size={14} />{/if}</button
    >
    <select
      aria-label="Console detail"
      bind:value={$verbose}
      on:change={() => report("Console detail changed")}
      ><option value={false}>Important only</option><option value={true}
        >Verbose</option
      ></select
    >
    <button on:click={saveLog}
      ><ScrollText size={15} />{$recording ? "Recording" : "Save log"}</button
    >
  </div>
  {#if !collapsed}
    <div
      class="output"
      bind:this={output}
      style:height={height + "px"}
      role="region"
      aria-label="Recent events"
    >
      {#each rows as row (row)}<div>
          <time>{row.time}</time>{row.text}
        </div>{:else}Important activity appears here.{/each}
    </div>
  {/if}
</section>

<style>
  section {
    background: var(--rail);
    border-top: 1px solid var(--line);
    min-width: 0;
  }
  .grip {
    display: block;
    width: 100%;
    height: 7px;
    padding: 0;
    cursor: ns-resize;
    touch-action: none;
    background: linear-gradient(var(--muted), var(--muted)) center/40px 2px
      no-repeat;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 12px;
  }
  .bar button,
  .bar select {
    font-size: 12px;
    padding: 4px 8px;
    min-height: 26px;
  }
  select {
    margin-left: auto;
  }
  .output {
    font:
      12px/20px Consolas,
      monospace;
    overflow: auto;
    max-height: 32vh;
    background: var(--tint);
    padding-inline: 20px;
  }
  time {
    display: inline-block;
    min-width: 12ch;
    color: var(--muted);
    margin-right: 12px;
  }
</style>
