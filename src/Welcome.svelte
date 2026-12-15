<script lang="ts">
  import {
    FolderOpen,
    Building2,
    Cloud,
    Link2,
    ChevronRight,
    Search,
    FolderClock,
    FolderInput,
    X,
  } from "@lucide/svelte";
  import ThemePicker from "./ThemePicker.svelte";
  import RecentProjects from "./RecentProjects.svelte";
  import logo from "../assets/kalasetu.svg";
  import brand from "../assets/tplusplus.png";
  export let recent: string[];
  export let busy: boolean;
  export let expert: boolean;
  export let open: (path?: string) => void;
  export let accounts: () => void;
  export let workspaces: () => void;
  export let join: () => void;
  export let forget: (root: string) => void;
  let query = "";
  $: filtered = recent.filter((root) =>
    root.toLowerCase().includes(query.trim().toLowerCase()),
  );
</script>

<main class="welcome">
  <div class="window">
    <div class="mast">
      <div class="wordmark"><img src={logo} alt="" />KalaSetu</div>
      <ThemePicker />
    </div>
    <div class="columns">
      <section class="start">
        <h1>Get started</h1>
        <div class="choices">
          <button
            class="launch featured"
            disabled={busy}
            on:click={() => open()}
            title="Open a local Git project (Ctrl+O)"
            ><FolderOpen />{busy ? "Opening…" : "Open project"}<ChevronRight
              size={18}
            /></button
          >
          <button
            class="launch"
            disabled={busy}
            on:click={accounts}
            title="Browse projects on GitHub or Gitea"
            ><Cloud />Browse GitHub &amp; Gitea<ChevronRight
              size={18}
            /></button
          >
          <button
            class="launch"
            disabled={busy}
            on:click={join}
            title="Git clone · Download a project from a link"
            ><Link2 />{expert
              ? "Clone from URL"
              : "Join from a link"}<ChevronRight size={18} /></button
          >
          <button
            class="launch"
            disabled={busy}
            on:click={workspaces}
            title="Manage teams, projects and accounts"
            ><Building2 />Workspaces<ChevronRight size={18} /></button
          >
        </div>
      </section>
      <section class="recent" aria-labelledby="home-recent">
        <h2 id="home-recent">Recent projects</h2>
        {#if recent.length}
          <label class="finder"
            ><Search size={17} /><input
              type="search"
              aria-label="Search recent projects"
              placeholder="Search recent projects"
              bind:value={query}
            /></label
          >
          {#if filtered.length}<RecentProjects
              paths={filtered}
              disabled={busy}
              {open}
              {forget}
            />
          {:else}<button class="clear" on:click={() => (query = "")}
              ><X size={16} />No matches · Clear search</button
            >{/if}
        {:else}<div class="first">
            <FolderClock size={42} strokeWidth={1.5} /><strong
              >No recent projects</strong
            >
            <p>Open a folder or join a project to find it here next time.</p>
          </div>{/if}
        {#if recent.length < 3}
          <svg
            class="bridge"
            aria-hidden="true"
            viewBox="0 0 500 140"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
          >
            <circle cx="352" cy="70" r="50" fill="var(--glow)" stroke="none" />
            <path d="M-5 88Q200 -12 505 86 M-5 95Q200 -5 505 93" />
            {#each Array(34) as _, i}
              {@const t = i / 34}
              {@const a = -5 + 410 * t + 100 * t * t}
              {@const b = 88 - 200 * t + 198 * t * t}
              <path d={"M" + a + " " + b + "v7"} />
            {/each}
            <path
              d="M0 117Q50 37 102 113 Q150 -2 218 111 Q280 -4 346 109 Q410 28 479 112 L510 99 M-5 119Q50 105 130 117 T320 117 T510 112 M75 129Q150 124 234 129 T410 126"
            />
          </svg>
        {/if}
      </section>
    </div>
    <footer>
      <img src={brand} alt="TPlusPlus Interactive" class="brand" /><span
        ><FolderInput size={16} />Drop a project folder here or press
        <kbd>Ctrl + O</kbd></span
      ><small>v0.5.1</small>
    </footer>
  </div>
</main>

<style>
  .welcome {
    overflow: auto;
    place-items: center;
    padding: clamp(22px, 5vh, 70px) 5vw;
    background: var(--sky);
    isolation: isolate;
    position: relative;
  }
  .welcome:before,
  .welcome:after {
    content: "";
    position: fixed;
    inset: -48% -15% 35% 27%;
    transform: rotate(-26deg);
    border-radius: 52%;
    pointer-events: none;
    z-index: -1;
    box-shadow:
      inset 0 -10px 12px #ffffff2e,
      inset 0 -30px 55px var(--haze),
      0 2px 3px #fff6,
      0 28px 46px var(--shade);
    background: linear-gradient(160deg, transparent 48%, var(--haze));
  }
  .welcome:after {
    inset: 53% 19% -70% -28%;
    transform: rotate(19deg) scaleY(-1);
  }
  .window {
    width: min(1080px, 100%);
    border-radius: 40px;
    padding: clamp(26px, 3.3vw, 50px);
    background: var(--glass);
    border: 1px solid var(--rim);
    box-shadow:
      var(--shine),
      0 3px 6px #11162d1c,
      18px 32px 60px var(--shade);
    backdrop-filter: blur(32px) saturate(130%);
  }
  .mast,
  .launch,
  footer span {
    display: flex;
    align-items: center;
  }
  .mast,
  footer {
    justify-content: space-between;
    gap: 14px;
  }
  .wordmark {
    font-size: 30px;
    letter-spacing: -1.25px;
  }
  .wordmark img {
    width: 45px;
    filter: drop-shadow(0 3px 4px #25140426);
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(285px, 0.85fr) minmax(0, 1.24fr);
    gap: clamp(28px, 4vw, 68px);
    margin: clamp(24px, 4.6vh, 55px) 0;
  }
  .start {
    padding: 21px 0 22px;
    align-self: center;
  }
  h1,
  h2 {
    font-size: clamp(23px, 2.15vw, 30px);
    letter-spacing: -0.04em;
    font-weight: 660;
    line-height: 1.25;
    margin: 0 0 20px;
  }
  .choices {
    display: grid;
    gap: 16px;
  }
  .launch {
    width: 100%;
    min-height: 59px;
    gap: 16px;
    border-radius: 40px;
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.15px;
    padding: 13px 21px;
    background: var(--button);
    border: 1px solid var(--rim);
    box-shadow:
      var(--shine),
      0 3px 5px var(--shade),
      7px 11px 16px var(--shade);
    transition:
      transform 0.15s,
      filter 0.15s;
  }
  .launch :global(svg:first-child) {
    width: 22px;
    color: var(--gold);
  }
  .launch :global(svg:last-child) {
    margin-left: auto;
    opacity: 0.7;
  }
  .launch.featured {
    background: var(--primary);
    color: var(--on-primary);
    box-shadow:
      var(--shine),
      0 3px 7px var(--shade),
      6px 10px 20px var(--bloom);
  }
  .featured :global(svg:first-child) {
    color: inherit;
  }
  .launch:hover:enabled {
    transform: translateY(-2px);
    filter: brightness(1.05);
  }
  .launch:active:enabled {
    transform: translateY(1px);
  }
  .recent {
    position: relative;
    isolation: isolate;
    border: 1px solid var(--rim);
    border-radius: 29px;
    padding: 24px 26px;
    box-shadow:
      var(--shine),
      5px 12px 26px var(--shade);
    background:
      radial-gradient(ellipse at 91% 112%, var(--glow), transparent 56%),
      linear-gradient(145deg, var(--raised), var(--tint));
  }
  .finder {
    border-radius: 30px;
    border: 1px solid var(--rim);
    background: var(--field);
    color: var(--muted);
    box-shadow: inset 0 2px 4px #17162612;
    margin-bottom: 14px;
    padding: 12px 16px;
  }
  .finder input {
    flex: 1;
    width: 100%;
    color: var(--ink);
  }
  .bridge {
    position: absolute;
    bottom: 2%;
    left: 3%;
    width: 94%;
    max-height: 34%;
    color: var(--gold);
    opacity: 0.39;
    z-index: -1;
  }
  .first {
    display: grid;
    justify-items: center;
    text-align: center;
    gap: 9px;
    padding: 16px 5% 85px;
  }
  .first :global(svg) {
    color: var(--gold);
  }
  .first strong {
    font-size: 17px;
  }
  .first p {
    max-width: 270px;
  }
  footer {
    border-top: 1px solid var(--line);
    padding-top: 20px;
  }
  footer span {
    gap: 7px;
    font-size: 13px;
  }
  .brand {
    width: 110px;
  }
  @media (max-height: 740px) {
    .window {
      padding: 22px 32px;
      border-radius: 30px;
    }
    .columns {
      margin: 18px 0;
    }
    .recent {
      padding: 16px 20px;
    }
    .launch {
      min-height: 50px;
      padding-block: 10px;
    }
    .choices {
      gap: 12px;
    }
    h1,
    h2 {
      margin-bottom: 12px;
    }
    footer {
      padding-top: 12px;
    }
    .finder {
      padding-block: 8px;
      margin-bottom: 9px;
    }
    .start {
      padding-block: 12px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .launch {
      transition: none;
    }
    .launch:hover:enabled {
      transform: none;
    }
  }
</style>
