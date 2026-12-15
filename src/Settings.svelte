<script lang="ts">
  import {
    Blocks,
    Settings,
    ScrollText,
    HardDrive,
    Users,
    ChevronRight,
  } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { invoke } from "./activity";
  import { Download, RefreshCw } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  import ThemePicker from "./ThemePicker.svelte";
  import {
    polling,
    notifications,
    verbose,
    recording,
    toggleLog,
    report,
  } from "./activity";
  export let available = "";
  let automatic = localStorage.getItem("kalasetu.updateCheck") !== "false",
    checking = false,
    installing = false,
    status = "";
  async function check(silent = false) {
    if (checking || installing) return;
    checking = true;
    status = "";
    try {
      available = (await invoke<string | null>("check_updates")) ?? "";
      status = available ? "" : "You’re up to date.";
    } catch (e) {
      if (!silent) status = String(e);
    } finally {
      checking = false;
    }
  }
  async function install() {
    installing = true;
    status = "";
    try {
      await invoke("install_update", { version: available });
    } catch (e) {
      status = String(e);
    } finally {
      installing = false;
    }
  }
  onMount(() => {
    if (automatic) void check(true);
  });
  export let editors: () => void;
  export let studio: () => void;
  export let attention: boolean;
  export let expert: boolean;
  export let project: boolean;
  export let large: () => void;
  export let accounts: () => void;
  let dialog: HTMLDialogElement,
    log: HTMLDialogElement,
    waiting = false,
    problem = "";
  let compact = localStorage.getItem("kalasetu.compact") === "true";
  $: document.documentElement.dataset.compact = String(compact);
  export function open() {
    dialog.showModal();
    report("Open settings");
  }
  export function saveLog() {
    problem = "";
    log.showModal();
    report("Open log settings");
  }
  async function record() {
    waiting = true;
    problem = "";
    try {
      await toggleLog();
    } catch (e) {
      problem = String(e);
    } finally {
      waiting = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="prefs"
  on:cancel={(e) => {
    if (installing) e.preventDefault();
  }}
>
  <DialogHeading
    id="prefs"
    disabled={installing}
    icon={Settings}
    close={() => dialog.close()}>Settings</DialogHeading
  >
  <div class="group">
    <button
      class="expert"
      role="switch"
      aria-checked={automatic}
      on:click={() => {
        automatic = !automatic;
        localStorage.setItem("kalasetu.updateCheck", String(automatic));
      }}
      ><span
        >KalaSetu 0.11.5<small
          >Automatically check GitHub for updates at startup</small
        ></span
      ><span class="switch"></span></button
    >
    {#if available}<button disabled={installing} on:click={install}
        ><Download size={16} />{installing
          ? "Downloading and verifying…"
          : "Install " + available}</button
      >
    {:else}<button disabled={checking} on:click={() => check()}
        ><RefreshCw size={16} />{checking
          ? "Checking…"
          : "Check for app updates"}</button
      >{/if}
    {#if status}<small role="status">{status}</small>{/if}
  </div>
  <button
    on:click={() => {
      dialog.close();
      studio();
    }}
    ><Users size={16} />{attention
      ? "Studio · Review cleanup"
      : "Studio · Managed copies"}</button
  >
  <h3>Theme</h3>
  <ThemePicker />
  <div class="group">
    <button
      class="expert"
      role="switch"
      aria-checked={expert}
      on:click={() => {
        expert = !expert;
        localStorage.setItem("kalasetu.expert", String(expert));
        report("Expert mode " + (expert ? "on" : "off"));
      }}
      ><span
        >Expert mode<small>Use Git terms like commit, push and fetch.</small
        ></span
      ><span class="switch"></span></button
    >
    <button
      class="expert"
      role="switch"
      aria-checked={compact}
      on:click={() => {
        compact = !compact;
        localStorage.setItem("kalasetu.compact", String(compact));
        report("Compact mode " + (compact ? "on" : "off"));
      }}
      ><span
        >Compact mode<small>Fit more files and versions on screen.</small></span
      ><span class="switch"></span></button
    >
  </div>
  <h3>Team updates</h3>
  <div class="group">
    <button
      class="expert"
      role="switch"
      aria-checked={$polling}
      on:click={() => {
        $polling = !$polling;
        report("Background checks changed");
      }}
      ><span
        >Check in the background<small
          >Contact the open project’s server every 90 seconds, including while
          minimized. Files stay untouched.</small
        ></span
      ><span class="switch"></span></button
    >
    <button
      class="expert"
      role="switch"
      aria-checked={$notifications}
      on:click={() => {
        $notifications = !$notifications;
        report("Desktop alerts changed");
      }}
      ><span
        >Windows notifications<small
          >Team updates, transfers and reservations.</small
        ></span
      ><span class="switch"></span></button
    >
  </div>
  <h3>Activity console</h3>
  <div class="group">
    <button
      class="expert"
      role="switch"
      aria-checked={$verbose}
      on:click={() => {
        $verbose = !$verbose;
        report("Console detail changed");
      }}
      ><span
        >Verbose output<small>Include background checks and previews.</small
        ></span
      ><span class="switch"></span></button
    >
    <button on:click={saveLog}
      ><ScrollText size={17} />Save log
      <small>{$recording ? "Recording" : "Off"}</small><ChevronRight
        size={15}
      /></button
    >
  </div>
  <h3>Applications</h3>
  <button
    class="secondary"
    on:click={() => {
      dialog.close();
      editors();
    }}><Blocks size={16} />Creative apps</button
  >
  {#if project}
    <h3>Current project</h3>
    <button
      class="secondary"
      on:click={() => {
        dialog.close();
        large();
      }}
      ><HardDrive size={17} />{expert
        ? "Git LFS tracking rules"
        : "Large file rules"}</button
    >
  {:else}
    <h3>Connections</h3>
    <button
      class="secondary"
      on:click={() => {
        dialog.close();
        accounts();
      }}><Users size={17} />Accounts</button
    >
  {/if}
  <div class="actions">
    <button
      class="primary"
      disabled={installing}
      on:click={() => dialog.close()}>Done</button
    >
  </div>
</dialog>
<dialog
  bind:this={log}
  aria-labelledby="log-settings"
  on:cancel={(e) => {
    if (waiting) e.preventDefault();
  }}
>
  <DialogHeading
    id="log-settings"
    icon={ScrollText}
    close={() => log.close()}
    disabled={waiting}>Save log</DialogHeading
  >
  {#if $recording}<strong>Recording to</strong>
    <p>{$recording}</p>{:else}<strong>Recording is off</strong>
    <p>
      Choose a new .log file outside your projects. Recording starts after you
      choose the file and ends when you stop it or quit KalaSetu.
    </p>{/if}
  <p>
    The log includes detailed actions and outcomes even when the console shows
    only important events. File contents, paths, messages and sign-in details
    stay out of the log.
  </p>
  {#if problem}<p role="alert" class="problem">{problem}</p>{/if}
  <div class="actions">
    <button disabled={waiting} on:click={() => log.close()}>Close</button
    ><button class="primary" disabled={waiting} on:click={record}
      >{$recording ? "Stop recording" : "Choose file and start"}</button
    >
  </div>
</dialog>

<style>
  dialog {
    width: min(500px, 90vw);
  }
  .group {
    margin-top: 12px;
    background: var(--tint);
    border-radius: 16px;
    padding: 4px;
  }
  .group button {
    width: 100%;
    padding: 12px;
    display: flex;
    align-items: center;
    text-align: left;
    gap: 10px;
  }
  .group button > span:first-child,
  .group button > small {
    flex: 1;
  }
  .group button > small {
    text-align: right;
  }
  small {
    display: block;
    font-weight: 400;
    color: var(--muted);
  }
  p {
    overflow-wrap: anywhere;
  }
</style>
