<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { Building2, RefreshCw, Plug, Trash2 } from "@lucide/svelte";
  import DialogHeading from "./DialogHeading.svelte";
  type Copy = {
    id: string;
    root: string;
    server: string;
    state: string;
    write: boolean;
    expires: number;
    offline: boolean;
    pending: string;
  };
  export let root: string;
  export let readOnly = false;
  export let attention = false;
  export let pause: () => void;
  let copies: Copy[] = [],
    dialog: HTMLDialogElement,
    server = localStorage.getItem("studio.origin") ?? "",
    code = "",
    waiting = false,
    problem = "",
    time = Date.now() / 1000;
  const normalized = (p: string) => p.replaceAll("\\", "/").toLowerCase();
  $: current = copies.find(
    (c) => normalized(c.root) === normalized(root) && c.state !== "recycled",
  );
  $: readOnly =
    !!current &&
    (!current.write || current.state !== "active" || current.expires <= time);
  $: attention = copies.some((c) => c.state === "requested");
  $: if (current && (current.state !== "active" || current.expires <= time))
    pause();
  async function sync(refresh: boolean) {
    if (waiting) return;
    waiting = true;
    try {
      copies = await invoke<Copy[]>("studio_copies", { refresh });
      time = Date.now() / 1000;
    } catch (e) {
      problem = String(e);
    } finally {
      waiting = false;
    }
  }
  onMount(() => {
    void sync(false).then(() => sync(true));
    const poll = setInterval(() => void sync(true), 120000),
      tick = setInterval(() => (time = Date.now() / 1000), 5000);
    return () => {
      clearInterval(poll);
      clearInterval(tick);
    };
  });
  export function open() {
    problem = code = "";
    dialog.showModal();
    void sync(false);
  }
  async function run(c?: Copy, accept = false) {
    if (waiting) return;
    waiting = true;
    problem = "";
    try {
      if (c) {
        await invoke("review_cleanup", { id: c.id, accept });
      } else {
        server = server.trim().replace(/\/+$/, "");
        await invoke("connect_studio", {
          server,
          code: code.trim(),
          expected: root,
        });
        localStorage.setItem("studio.origin", server);
      }
    } catch (e) {
      problem = String(e);
    } finally {
      waiting = false;
      code = "";
      await sync(false);
    }
  }
  function state(c: Copy, now: number) {
    if (c.pending) return "Confirmation pending";
    if (c.state === "active")
      return c.expires <= now
        ? "Access expired"
        : c.write
          ? "Can share"
          : "Read only";
    return (
      (
        {
          requested: "Cleanup requested",
          declined: "Cleanup declined",
          blocked: "Blocked",
          paused: "Check Gitea access",
          recycled: "Moved to Recycle Bin",
        } as Record<string, string>
      )[c.state] ?? "Check access"
    );
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="studio-title"
  on:close={() => (code = "")}
>
  <DialogHeading id="studio-title" icon={Building2} close={() => dialog.close()}
    >KalaSetu Studio</DialogHeading
  >
  {#if root && !current}
    <form on:submit|preventDefault={() => run()}>
      <p>
        Sign in to your studio website with Gitea. Create a connection code for
        this project and computer.
      </p>
      <small>{root}</small>
      <label
        >Studio address<input
          type="url"
          required
          placeholder="https://studio.example.com"
          bind:value={server}
        /></label
      >
      <label
        >One-time connection code<input
          type="password"
          autocomplete="off"
          maxlength="32"
          required
          bind:value={code}
        /></label
      >
      <button
        class="primary"
        disabled={waiting || !server || code.trim().length !== 32}
        ><Plug size={16} />Connect this copy</button
      >
    </form>
  {:else if !root}<p>
      Open an HTTPS project and select Studio to connect it. You can review
      existing copies here.
    </p>{/if}
  {#if copies.length}
    <div class="row">
      <h3>Managed copies</h3>
      <button
        disabled={waiting}
        on:click={() => {
          problem = "";
          void sync(true);
        }}><RefreshCw size={16} />Check access</button
      >
    </div>
    {#each copies as c (c.id)}
      <section>
        <strong>{state(c, time)}{c.offline ? " · Offline" : ""}</strong><small
          >{c.server}</small
        >
        <p>{c.root}</p>
        {#if c.state === "active"}<small
            >Offline access ends {new Date(
              c.expires * 1000,
            ).toLocaleString()}</small
          >{/if}
        {#if c.state === "requested" && !c.pending}
          <p>
            Studio has requested cleanup. Preserve your work and close editors
            before moving this folder to the Windows Recycle Bin. Declining
            leaves access blocked.
          </p>
          <div class="row">
            <button disabled={waiting} on:click={() => run(c)}>Decline</button
            ><button disabled={waiting} on:click={() => run(c, true)}
              ><Trash2 size={16} />Review cleanup</button
            >
          </div>
        {/if}
      </section>
    {/each}
  {/if}
  {#if waiting}<p role="status">Checking Studio…</p>{/if}
  {#if problem}<p role="alert">{problem}</p>{/if}
</dialog>

<style>
  dialog {
    width: min(520px, 92vw);
    overflow-wrap: anywhere;
  }
  form,
  label,
  section {
    display: grid;
    gap: 10px;
  }
  section {
    border-top: 1px solid currentColor;
    padding: 14px 0;
    gap: 6px;
  }
  small {
    display: block;
    opacity: 0.85;
  }
  p {
    margin: 0.5em 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    justify-content: space-between;
    flex-wrap: wrap;
    margin-top: 12px;
  }
  input {
    width: 100%;
    min-width: 0;
  }
</style>
