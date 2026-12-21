<script lang="ts">
  import type { Snippet } from "svelte";
  import { picture, type Game } from "./api";

  let { game, summary, actions }: { game: Game; summary: string; actions: Snippet } = $props();
</script>

<header style:--art={game.art.hero ? `url("${picture(game.art.hero)}")` : "none"}>
  <div class="title">
    {#if game.art.logo}
      <img src={picture(game.art.logo)} alt={game.name} />
    {:else}
      <h1>{game.name}</h1>
    {/if}
    <p>{summary}</p>
  </div>
  <div class="actions">{@render actions()}</div>
</header>

<style>
  header {
    display: flex;
    align-items: flex-end;
    gap: 1rem;
    flex: none;
    height: 13.5rem;
    padding: 1.6rem 2rem;
    box-sizing: border-box;
    /* The art fades into the page below and into shadow on the left, where
       the title sits. */
    background:
      linear-gradient(to top, var(--obsidian) 0%, transparent 70%),
      linear-gradient(to right, color-mix(in srgb, var(--obsidian) 88%, transparent) 0%, transparent 68%),
      var(--art) center 22% / cover,
      var(--panel);
  }

  .title {
    flex: 1;
    min-width: 0;
  }

  img {
    display: block;
    max-width: min(20rem, 100%);
    max-height: 5.6rem;
    object-fit: contain;
    object-position: left bottom;
    filter: drop-shadow(0 2px 14px rgb(0 0 0 / 0.75));
  }

  h1 {
    margin: 0;
    font-size: 1.9rem;
    font-weight: 800;
    letter-spacing: -0.02em;
    text-shadow: 0 2px 14px rgb(0 0 0 / 0.75);
  }

  p {
    margin: 0.7rem 0 0;
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--grey);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
</style>
