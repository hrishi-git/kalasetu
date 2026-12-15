<script lang="ts">
  import {
    Blocks,
    Settings,
    ExternalLink,
    FolderOpen,
    Globe,
    Unlink,
  } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke } from "./activity";
  import { basename } from "./files";
  export let root: string;
  const tools = [
    "Godot",
    "Affinity",
    "Three.js",
    "Unity",
    "Unreal",
    "Blender",
    "Photoshop",
  ];
  const hints: Record<string, string> = {
    Godot:
      "Choose a Godot editor executable. Opens project.godot in editor mode.",
    Affinity:
      "Choose Affinity, Photo, Designer or Publisher. Opens .af, .afdesign, .afphoto, .afpub and compatible images.",
    "Three.js":
      "Choose VS Code, Cursor, VSCodium, Zed or WebStorm. Opens the folder of a package that lists three as a dependency.",
    Unity:
      "Choose Unity.exe for the correct editor version. Opens a project containing ProjectSettings/ProjectVersion.txt.",
    Unreal:
      "Choose UnrealEditor.exe or UE4Editor.exe to open a .uproject file.",
    Blender:
      "Choose blender.exe. Opens .blend files with automatic script execution disabled.",
    Photoshop: "Choose Photoshop.exe to open PSD, PSB or compatible images.",
  };
  type Apps = Record<string, string>;
  let dialog: HTMLDialogElement,
    apps: Apps = {},
    projects: Record<string, string[]> = {},
    tool = "",
    selected = "",
    path = "",
    busy = false,
    problem = "",
    message = "",
    port = 5173;
  function compatible(t: string, file: string) {
    const formats: Record<string, RegExp> = {
      Affinity:
        /\.(af|afphoto|afdesign|afpub|png|jpe?g|tiff?|psd|webp|svg|pdf)$/i,
      Photoshop: /\.(psd|psb|png|jpe?g|tiff?|exr|tga|webp)$/i,
    };
    return !!file && (projects[t]?.includes(file) || formats[t]?.test(file));
  }
  function options(t: string, p: Record<string, string[]>, file: string) {
    const rows = p[t] ?? [];
    return compatible(t, file)
      ? [file, ...rows.filter((r) => r !== file)]
      : rows;
  }
  $: targets = options(tool, projects, path);
  function choose(t: string) {
    tool = t;
    selected = options(t, projects, path)[0] ?? "";
    problem = message = "";
  }
  export async function open(file = "") {
    busy = true;
    path = file;
    problem = message = "";
    projects = {};
    tool = "";
    dialog.showModal();
    try {
      const data = await invoke<{
        apps: Apps;
        projects: Record<string, string[]>;
      }>("editor_targets", { expected: root });
      apps = data.apps;
      projects = data.projects;
      choose(
        tools.find((t) => projects[t]?.includes(file)) ??
          tools.find((t) => compatible(t, file)) ??
          tools.find((t) => projects[t]?.length) ??
          tools[0],
      );
    } catch (e) {
      problem = String(e);
    } finally {
      busy = false;
    }
  }
  async function configure(forget = false) {
    busy = true;
    problem = message = "";
    try {
      apps = await invoke("choose_editor", { tool, forget });
    } catch (e) {
      problem = String(e);
    } finally {
      busy = false;
    }
  }
  async function launch(browser = false) {
    busy = true;
    problem = message = "";
    try {
      if (
        await invoke("launch_editor", {
          expected: root,
          tool,
          name: selected,
          port: browser ? port : null,
        })
      )
        message = browser ? "Opened local preview." : "Sent to " + tool + ".";
    } catch (e) {
      problem = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="editor-title"
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <DialogHeading
    id="editor-title"
    icon={Blocks}
    disabled={busy}
    context={path ? basename(path) : ""}
    close={() => dialog.close()}>Creative apps</DialogHeading
  >
  <p>
    Choose an installed editor once on this computer. Only open projects you
    trust.
  </p>
  <div class="picker">
    <div class="tools">
      {#each tools as t}<button
          disabled={busy}
          class:active={tool === t}
          aria-pressed={tool === t}
          on:click={() => choose(t)}
          >{t}{#if projects[t]?.length}<b>{projects[t].length}</b>{/if}</button
        >{/each}
    </div>
    <section>
      {#if tool}<h3>{tool}</h3>
        <p>{hints[tool]}</p>
        {#if apps[tool]}<small>{apps[tool]}</small>{/if}
        <div class="row">
          <button class="secondary" disabled={busy} on:click={() => configure()}
            ><Settings size={15} />{apps[tool]
              ? "Change app"
              : "Choose app"}</button
          >
          {#if apps[tool]}<button
              disabled={busy}
              title="Forget application path"
              on:click={() => configure(true)}
              ><Unlink size={15} />Forget</button
            >{/if}
        </div>
        {#if targets.length}
          <label
            >Open in {tool}<select bind:value={selected} disabled={busy}
              >{#each targets as name}<option value={name}>{name}</option
                >{/each}</select
            ></label
          >
          <button
            class="primary"
            disabled={busy || !apps[tool] || !selected}
            on:click={() => launch()}
            ><ExternalLink size={16} />Open {tool === "Three.js"
              ? "project folder"
              : tool}</button
          >
          {#if tool === "Three.js"}<h4>Local preview</h4>
            <p>
              Use a development server you’ve already started on this computer.
            </p>
            <div class="row">
              <input
                type="number"
                min="1024"
                max="65535"
                bind:value={port}
                aria-label="Local preview port"
              /><button
                class="secondary"
                disabled={busy ||
                  !Number.isInteger(port) ||
                  port < 1024 ||
                  port > 65535}
                on:click={() => launch(true)}
                ><Globe size={16} />Open preview</button
              >
            </div>{/if}
        {:else if root}<p>
            <FolderOpen size={16} /> No matching project or selected file. Right-click
            an image in Files to choose a compatible app.
          </p>{/if}
      {/if}
      {#if busy}<p role="status">Checking…</p>{/if}
      {#if message}<p role="status">{message}</p>{/if}
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </section>
  </div>
</dialog>

<style>
  dialog {
    width: min(800px, 92vw);
  }
  .picker {
    display: grid;
    grid-template-columns: 164px minmax(0, 1fr);
    gap: 16px;
  }
  .tools button {
    width: 100%;
    justify-content: space-between;
    padding: 11px;
  }
  section {
    background: var(--tint);
    border-radius: 16px;
    padding: 18px;
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 12px 0;
    flex-wrap: wrap;
  }
  label {
    display: block;
    padding: 0;
    background: none;
    border: none;
    margin: 20px 0 10px;
  }
  select {
    display: block;
    width: 100%;
    margin-top: 6px;
  }
  input {
    background: var(--field);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px;
    width: 96px;
  }
</style>
