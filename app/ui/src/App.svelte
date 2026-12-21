<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Conflicts from "./lib/Conflicts.svelte";
  import GameRail from "./lib/GameRail.svelte";
  import Hero from "./lib/Hero.svelte";
  import ModList from "./lib/ModList.svelte";
  import * as api from "./lib/api";
  import type { Conflict, Game, Mod } from "./lib/api";

  let games = $state<Game[]>([]);
  let selected = $state<Game>();
  let mods = $state<Mod[]>([]);
  let conflicts = $state<Conflict[]>([]);
  /** What is happening right now, in words; empty when idle. */
  let busy = $state("");
  let error = $state("");
  let running = $state<string[]>([]);
  let dropping = $state(false);
  let writesToGameFolder = $state(false);

  const fail = (reason: unknown) => (error = String(reason));

  let summary = $derived.by(() => {
    if (!mods.length) return "No mods yet";
    const on = mods.filter((mod) => mod.enabled).length;
    return `${mods.length} ${mods.length === 1 ? "mod" : "mods"} · ${on} on`;
  });

  let isRunning = $derived(!!selected && running.includes(selected.id));

  api.loadGames().then((loaded) => {
    games = loaded;
    selected = loaded.find((game) => game.install_dir);
  }, fail);
  api.writesToGameFolder().then((value) => (writesToGameFolder = value), fail);

  // Reload whenever another game is picked.
  $effect(() => {
    const game = selected;
    mods = [];
    conflicts = [];
    if (game) refresh(game);
  });

  async function refresh(game: Game) {
    try {
      const loaded = await api.loadMods(game.id);
      if (selected?.id !== game.id) return;
      mods = loaded;
      const found = await api.findConflicts(game.id);
      if (selected?.id === game.id) conflicts = found;
    } catch (reason) {
      fail(reason);
    }
  }

  /** Runs one action on the selected game, showing `label` meanwhile. */
  async function act(label: string, action: (game: Game) => Promise<unknown>) {
    const game = selected;
    if (!game || busy) return;
    busy = label;
    error = "";
    try {
      await action(game);
    } catch (reason) {
      fail(reason);
    }
    busy = "";
    await refresh(game);
  }

  const reorder = (next: Mod[]) => {
    mods = next;
    return act("Saving", (game) => api.saveOrder(game.id, next));
  };
  const remove = (mod: Mod) => act(`Removing ${mod.name}`, (game) => api.removeMod(game.id, mod.id));
  const install = (archives: string[]) =>
    act("Installing", async (game) => {
      for (const archive of archives) {
        busy = `Installing ${archive.split(/[\\/]/).pop()}`;
        await api.installMod(game.id, archive);
      }
    });
  const start = () =>
    act("Starting", async (game) => {
      await api.play(game.id);
      // Only where the game is watched does it ever leave this list again.
      if (!writesToGameFolder) running = [...running, game.id];
    });
  const restore = () => act("Restoring the game folder", (game) => api.restore(game.id));

  getCurrentWebview().onDragDropEvent(({ payload }) => {
    dropping = payload.type === "enter" || payload.type === "over";
    if (payload.type === "drop") install(payload.paths);
  });
  listen<[string, { Ok: null } | { Err: string }]>("game-exited", ({ payload: [gameId, outcome] }) => {
    running = running.filter((id) => id !== gameId);
    if ("Err" in outcome) fail(outcome.Err);
  });
</script>

<div class="shell">
  <GameRail {games} bind:selected />
  <main>
    {#if selected}
      <Hero game={selected} {summary}>
        {#snippet actions()}
          {#if writesToGameFolder}
            <button class="quiet" disabled={!!busy} onclick={restore}>Restore game folder</button>
          {/if}
          <button class={["play", { running: isRunning }]} disabled={!!busy || isRunning} onclick={start}>
            {isRunning ? "Running" : "Play"}
          </button>
        {/snippet}
      </Hero>

      <section>
        {#if mods.length}
          <div class="heading">
            <h2>Mods</h2>
            <p>Higher in the list wins</p>
          </div>
          <ModList {mods} {conflicts} onchange={reorder} onremove={remove} />
          {#if conflicts.length}
            <Conflicts {conflicts} />
          {/if}
        {:else}
          <div class="empty">
            <p class="lead">Drop a mod here to install it</p>
            <p>A .zip, .7z or .rar you downloaded. Nothing is written to the game folder.</p>
          </div>
        {/if}
      </section>
    {:else if games.length}
      <div class="empty tall">
        <p class="lead">No supported games found</p>
        <p>openmodkit looks in your Steam libraries. Install a supported game in Steam, then start openmodkit again.</p>
      </div>
    {/if}
  </main>

  <div class="notices" aria-live="polite">
    {#if busy}
      <p class="notice"><span class="spinner"></span>{busy}</p>
    {/if}
    {#if error}
      <p class="notice error" role="alert">
        <span>{error}</span>
        <button aria-label="Dismiss" onclick={() => (error = "")}>×</button>
      </p>
    {/if}
  </div>

  {#if dropping && selected}
    <div class="drop"><p>Drop to install into {selected.name}</p></div>
  {/if}
</div>

<style>
  .shell {
    position: relative;
    display: flex;
    height: 100%;
  }

  main {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }

  section {
    flex: 1;
    padding: 0.4rem 2rem 5rem;
  }

  .heading {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
    margin-bottom: 0.8rem;
  }

  h2 {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 800;
    letter-spacing: -0.01em;
  }

  .heading p {
    margin: 0;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
  }

  button {
    border: 0;
    border-radius: 999px;
    font-weight: 800;
    cursor: pointer;
    transition:
      scale 140ms var(--ease),
      box-shadow 140ms var(--ease),
      opacity 140ms var(--ease);
  }

  button:disabled {
    cursor: default;
  }

  .play {
    padding: 0.85rem 2.6rem;
    background: var(--terracotta);
    color: var(--obsidian);
    font-size: 1.05rem;
    box-shadow: var(--glow);
  }

  .play:hover:not(:disabled) {
    scale: 1.04;
  }

  .play:active:not(:disabled) {
    scale: 0.98;
  }

  .play:disabled:not(.running) {
    opacity: 0.6;
  }

  .play.running {
    background: var(--panel);
    color: var(--lilac);
    box-shadow: none;
  }

  /* Filled, never outlined: over artwork an outline reads as a hole. */
  .quiet {
    padding: 0.85rem 1.3rem;
    background: color-mix(in srgb, var(--panel) 88%, transparent);
    color: var(--pale);
    font-weight: 700;
    backdrop-filter: blur(8px);
  }

  .quiet:disabled {
    opacity: 0.6;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    min-height: 11rem;
    margin-top: 0.6rem;
    padding: 2rem;
    border: 2px dashed color-mix(in srgb, var(--muted) 50%, transparent);
    border-radius: 18px;
    color: var(--muted);
    text-align: center;
  }

  .empty.tall {
    flex: 1;
    margin: 2rem;
  }

  .empty p {
    max-width: 26rem;
    margin: 0;
    font-size: 0.85rem;
    font-weight: 600;
  }

  .empty .lead {
    font-size: 1.1rem;
    font-weight: 800;
    color: var(--grey);
  }

  .notices {
    position: absolute;
    right: 1.5rem;
    bottom: 1.5rem;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.5rem;
    max-width: 30rem;
    pointer-events: none;
  }

  .notice {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    margin: 0;
    padding: 0.7rem 1.1rem;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--panel);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.5);
    font-size: 0.85rem;
    font-weight: 600;
    pointer-events: auto;
  }

  .notice.error {
    align-items: flex-start;
    border-color: color-mix(in srgb, var(--rose) 45%, transparent);
    color: var(--warm-white);
    user-select: text;
  }

  .notice.error::before {
    content: "";
    flex: none;
    width: 0.55rem;
    height: 0.55rem;
    margin-top: 0.35rem;
    border-radius: 50%;
    background: var(--rose);
  }

  .notice button {
    flex: none;
    width: 1.5rem;
    height: 1.5rem;
    margin: -0.1rem -0.4rem 0 0;
    background: none;
    color: var(--grey);
    font-size: 1rem;
  }

  .notice button:hover {
    background: var(--dusk);
  }

  .spinner {
    width: 0.9rem;
    height: 0.9rem;
    border: 2px solid var(--dusk);
    border-top-color: var(--lilac);
    border-radius: 50%;
    animation: spin 700ms linear infinite;
  }

  @keyframes spin {
    to {
      rotate: 360deg;
    }
  }

  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--obsidian) 82%, transparent);
    backdrop-filter: blur(6px);
  }

  .drop p {
    margin: 0;
    padding: 2.5rem 3.5rem;
    border: 2px dashed var(--terracotta);
    border-radius: 22px;
    font-size: 1.2rem;
    font-weight: 800;
    color: var(--terracotta);
  }
</style>
