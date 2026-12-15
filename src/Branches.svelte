<script lang="ts">
  import DialogHeading from "./DialogHeading.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    GitBranch,
    GitMerge,
    Plus,
    ArrowRight,
    Check,
    ArrowLeft,
    Trash2,
  } from "@lucide/svelte";
  export let root: string;
  export let current: string;
  export let head: string;
  export let dirty: boolean;
  export let done: (notice: string) => Promise<void>;
  type Branch = {
    included: boolean;
    name: string;
    tip: string;
    title: string;
    date: string;
  };
  let dialog: HTMLDialogElement,
    branches: Branch[] = [],
    name = "",
    error = "",
    busy = false;
  type Op = "create" | "switch" | "merge" | "end";
  let review: { action: Op; name: string; tip: string } | null = null;
  const labels = {
    create: "Create and switch",
    switch: "Switch branch",
    merge: "Merge locally",
    end: "End local branch",
  };
  export async function open() {
    review = null;
    error = name = "";
    busy = true;
    branches = [];
    dialog.showModal();
    try {
      branches = await invoke("local_branches", { expected: root });
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  async function apply() {
    if (!review || busy) return;
    busy = true;
    error = "";
    try {
      const message = await invoke<string>("branch_action", {
        expected: root,
        change: { ...review, current, head },
      });
      dialog.close();
      await done(message);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  function choose(action: Op, b: Branch) {
    error = "";
    review = { action, name: b.name, tip: b.tip };
  }
  $: blocked = dirty || !head || current === "Detached HEAD";
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="branch-title"
  on:cancel={(e) => {
    if (busy) e.preventDefault();
  }}
>
  <DialogHeading
    id="branch-title"
    icon={GitBranch}
    disabled={busy}
    close={() => dialog.close()}>Branches</DialogHeading
  >
  {#if busy}<progress aria-label="Checking branch"></progress>
  {:else if review}
    <h3>{labels[review.action]}</h3>
    <div class="flow">
      <GitBranch size={18} />{["merge", "end"].includes(review.action)
        ? review.name
        : current}
      {#if review.action !== "end"}<ArrowRight size={18} />{review.action ===
        "merge"
          ? current
          : review.name}{/if}
    </div>
    <p>
      {review.action === "end"
        ? "Remove the local branch “" +
          review.name +
          "”? This only works after its versions are included in " +
          current +
          ". The server copy stays in place."
        : review.action === "merge"
          ? "Bring saved work from " +
            review.name +
            " into " +
            current +
            ". Both branches stay available. Review the result before uploading."
          : review.action === "switch"
            ? "Your files will change to the versions saved on " +
              review.name +
              "."
            : "Start a separate line of work from " +
              current +
              ". It stays on this computer until you upload."}
    </p>
    <div class="actions">
      <button
        on:click={() => {
          review = null;
          error = "";
        }}><ArrowLeft size={16} />Back</button
      ><button
        class="primary"
        class:reverting={review.action === "end"}
        on:click={apply}><Check size={16} />{labels[review.action]}</button
      >
    </div>
  {:else}
    <div class="flow">
      <GitBranch size={18} />{current}<small>Working here</small>
    </div>
    {#if blocked}<p>
        {!head
          ? "Save your first version to start branching."
          : dirty
            ? "Save or move your local changes before managing branches."
            : "Switch to a named branch in Git first."}
      </p>
    {:else}
      <p>Start a branch to try a new idea without changing {current}.</p>
    {/if}
    <form
      on:submit|preventDefault={() => {
        if (!blocked && name.trim())
          review = { name: name.trim(), tip: "", action: "create" };
      }}
    >
      <input
        class="field"
        aria-label="New branch name"
        disabled={blocked}
        bind:value={name}
        placeholder="art/lighting"
      /><button class="secondary" disabled={blocked || !name.trim()}
        ><Plus size={16} />New branch</button
      >
    </form>
    <h4>Local branches</h4>
    <p>
      To finish work, switch to the branch that should receive it, merge your
      work, then end the merged branch.
    </p>
    <div class="tree">
      {#each branches as b}
        <div class="node" class:here={b.name === current}>
          <strong>{b.name}</strong>{#if b.name === current}<Check
              size={15}
            />{/if}
          <small>{b.title} · {new Date(b.date).toLocaleString()}</small>
          {#if b.name !== current}<small class:included={b.included}
              >{b.included
                ? "Already included in " + current
                : "Has work outside " + current}</small
            >
            <div class="line">
              <button
                class="secondary"
                disabled={blocked}
                on:click={() => choose("switch", b)}
                ><GitBranch size={16} />Switch</button
              >
              <button
                class="secondary"
                disabled={blocked || b.included}
                on:click={() => choose("merge", b)}
                ><GitMerge size={15} />Merge into {current}</button
              >
              <button
                disabled={blocked || !b.included}
                title="End only after merging into this branch"
                on:click={() => choose("end", b)}
                ><Trash2 size={16} />End branch</button
              >
            </div>{/if}
        </div>
      {/each}
    </div>
  {/if}
  {#if error}<p role="alert" class="problem">{error}</p>{/if}
</dialog>

<style>
  .included {
    color: var(--positive);
  }
  button:disabled {
    cursor: not-allowed;
  }
  dialog {
    width: min(610px, 90vw);
  }
  .line,
  .flow,
  form {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .line {
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .flow {
    background: var(--focus);
    border-radius: 10px;
    color: var(--gold);
    padding: 14px;
    font-weight: 650;
    overflow-wrap: anywhere;
    flex-wrap: wrap;
  }
  .flow small {
    margin-left: auto;
  }
  form input.field {
    flex: 1;
    margin: 0;
    min-width: 0;
  }
  .tree {
    margin-left: 7px;
    border-left: 2px solid var(--line);
  }
  .node {
    padding: 6px 0 14px 20px;
    position: relative;
  }
  .node:before {
    content: "";
    position: absolute;
    left: -7px;
    top: 11px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--muted);
  }
  .node.here:before {
    background: var(--gold);
  }
  .here {
    color: var(--gold);
  }
  .node small {
    display: block;
    margin: 5px 0;
  }
  .node .line {
    justify-content: flex-start;
  }
  .node button {
    font-size: 13px;
    padding: 8px;
  }
</style>
