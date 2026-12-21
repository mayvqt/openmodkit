<script lang="ts">
  import { picture, type Game } from "./api";

  let { games, selected = $bindable() }: { games: Game[]; selected: Game | undefined } = $props();

  let installed = $derived(games.filter((game) => game.install_dir));
  let missing = $derived(games.filter((game) => !game.install_dir));
</script>

{#snippet cover(game: Game)}
  {#if game.art.cover}
    <img src={picture(game.art.cover)} alt="" />
  {:else}
    <span class="blank"></span>
  {/if}
{/snippet}

<nav aria-label="Games">
  <p class="brand">openmodkit</p>
  {#each installed as game (game.id)}
    <button class={{ current: game.id === selected?.id }} onclick={() => (selected = game)}>
      {@render cover(game)}
      <span>{game.name}</span>
    </button>
  {/each}
  {#if missing.length}
    <p class="heading">Not installed</p>
    {#each missing as game (game.id)}
      <div class="missing">
        {@render cover(game)}
        <span>{game.name}</span>
      </div>
    {/each}
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    flex: none;
    width: 15.5rem;
    padding: 1.1rem 0.7rem;
    box-sizing: border-box;
    background: var(--rail);
    border-right: 1px solid var(--line);
    overflow-y: auto;
  }

  .brand {
    margin: 0.1rem 0.6rem 1.2rem;
    font-size: 1.05rem;
    font-weight: 800;
    letter-spacing: -0.01em;
    color: var(--terracotta);
  }

  button,
  .missing {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.45rem 0.55rem;
    border: 0;
    border-radius: 12px;
    background: none;
    color: var(--grey);
    font-weight: 600;
    line-height: 1.25;
    text-align: left;
  }

  button {
    cursor: pointer;
    transition:
      background 140ms var(--ease),
      color 140ms var(--ease);
  }

  button:hover {
    background: var(--row);
    color: var(--pale);
  }

  button.current {
    background: var(--panel);
    color: var(--warm-white);
  }

  img,
  .blank {
    flex: none;
    width: 2.3rem;
    aspect-ratio: 2 / 3;
    border-radius: 6px;
    object-fit: cover;
    background: var(--panel);
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.4);
  }

  .heading {
    margin: 1.4rem 0.6rem 0.3rem;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .missing {
    color: var(--muted);
  }

  .missing img {
    filter: grayscale(1);
    opacity: 0.45;
  }
</style>
