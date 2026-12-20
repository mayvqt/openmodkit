<script lang="ts">
  import GameRail from "./lib/GameRail.svelte";
  import { loadGames, type Game } from "./lib/games";

  let games = $state<Game[]>([]);
  let selected = $state<Game>();
  let error = $state("");

  loadGames()
    .then((loaded) => {
      games = loaded;
      selected = loaded.find((game) => game.install_dir);
    })
    .catch((reason) => (error = `Could not load the game list: ${reason}`));
</script>

<div class="shell">
  <GameRail {games} bind:selected />
  <main>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {:else if selected}
      <h1>{selected.name}</h1>
      <p class="empty">No mods installed.</p>
    {:else if games.length}
      <p class="empty">None of the supported games were found in your Steam libraries.</p>
    {/if}
  </main>
</div>

<style>
  .shell {
    display: flex;
    height: 100%;
  }

  main {
    flex: 1;
    padding: 1.5rem 2rem;
    overflow: auto;
  }

  h1 {
    margin: 0 0 1.5rem;
    font-size: 1.4rem;
    font-weight: 600;
  }

  .empty {
    color: var(--muted);
  }

  .error {
    color: var(--rose);
  }
</style>
