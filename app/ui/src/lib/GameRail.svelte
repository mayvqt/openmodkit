<script lang="ts">
  import type { Game } from "./games";

  let { games, selected = $bindable() }: { games: Game[]; selected: Game | undefined } = $props();
</script>

<nav aria-label="Games">
  <p class="brand">openmodkit</p>
  {#each games.filter((game) => game.install_dir) as game (game.id)}
    <button class={{ current: game.id === selected?.id }} onclick={() => (selected = game)}>
      {game.name}
    </button>
  {/each}
  {#if games.some((game) => !game.install_dir)}
    <p class="heading">Not installed</p>
    {#each games.filter((game) => !game.install_dir) as game (game.id)}
      <p class="missing">{game.name}</p>
    {/each}
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    width: 16rem;
    padding: 1rem 0.75rem;
    border-right: 1px solid var(--panel);
    box-sizing: border-box;
  }

  .brand {
    margin: 0 0.5rem 1rem;
    font-weight: 700;
    color: var(--terracotta);
  }

  .heading {
    margin: 1.25rem 0.75rem 0.25rem;
    font-size: 0.7rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .missing {
    margin: 0;
    padding: 0.6rem 0.75rem;
    color: var(--muted);
  }

  button {
    padding: 0.6rem 0.75rem;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--grey);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button:hover {
    background: var(--panel);
    color: var(--pale);
  }

  button.current {
    background: var(--panel);
    color: var(--warm-white);
    box-shadow: inset 3px 0 0 var(--terracotta);
  }

  button:focus-visible {
    outline: 2px solid var(--lilac);
  }
</style>
