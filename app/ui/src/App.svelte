<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Conflicts from "./lib/Conflicts.svelte";
  import GameRail from "./lib/GameRail.svelte";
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

<div class={["shell", { dropping }]}>
  <GameRail {games} bind:selected />
  <main>
    {#if selected}
      <header>
        <h1>{selected.name}</h1>
        {#if writesToGameFolder}
          <button class="quiet" disabled={!!busy} onclick={restore}>Restore game folder</button>
        {/if}
        <button class="play" disabled={!!busy || running.includes(selected.id)} onclick={start}>
          {running.includes(selected.id) ? "Running" : "Play"}
        </button>
      </header>

      {#if error}
        <p class="error" role="alert">{error}</p>
      {/if}
      <p class="status" aria-live="polite">{busy}</p>

      {#if mods.length}
        <p class="hint">Higher in the list wins.</p>
        <ModList {mods} {conflicts} onchange={reorder} onremove={remove} />
        {#if conflicts.length}
          <Conflicts {conflicts} />
        {/if}
      {:else}
        <p class="empty">Drop a mod archive here to install it.</p>
      {/if}
    {:else if error}
      <p class="error" role="alert">{error}</p>
    {:else if games.length}
      <p class="empty">None of the supported games were found in your Steam libraries.</p>
    {/if}
  </main>
</div>

<style>
  .shell {
    display: flex;
    height: 100%;
    box-sizing: border-box;
    border: 2px solid transparent;
  }

  .shell.dropping {
    border-color: var(--terracotta);
  }

  main {
    flex: 1;
    min-width: 0;
    padding: 1.5rem 2rem;
    overflow: auto;
  }

  header {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  h1 {
    flex: 1;
    margin: 0;
    font-size: 1.4rem;
    font-weight: 600;
  }

  button {
    border: 0;
    border-radius: 8px;
    font: inherit;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  button:focus-visible {
    outline: 2px solid var(--lilac);
    outline-offset: 2px;
  }

  .play {
    padding: 0.6rem 1.8rem;
    background: var(--terracotta);
    color: var(--obsidian);
    font-weight: 700;
  }

  .quiet {
    padding: 0.6rem 1rem;
    background: var(--panel);
    color: var(--grey);
  }

  .status {
    min-height: 1.2rem;
    margin: 0.5rem 0;
    font-size: 0.85rem;
    color: var(--lilac);
  }

  .hint {
    margin: 0 0 0.6rem;
    font-size: 0.75rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .empty {
    margin-top: 3rem;
    text-align: center;
    color: var(--muted);
  }

  .error {
    padding: 0.6rem 0.9rem;
    border-radius: 8px;
    background: color-mix(in srgb, var(--rose) 15%, transparent);
    color: var(--rose);
  }
</style>
