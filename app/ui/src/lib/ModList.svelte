<script lang="ts">
  import { flip } from "svelte/animate";
  import type { Conflict, Mod } from "./api";

  let {
    mods,
    conflicts,
    onchange,
    onremove,
  }: {
    /** Lowest priority first, as the store keeps them. */
    mods: Mod[];
    conflicts: Conflict[];
    onchange: (mods: Mod[]) => void;
    onremove: (mod: Mod) => void;
  } = $props();

  /** The rows as they stand while one is being dragged; unset otherwise. */
  let dragged = $state<{ id: string; rows: Mod[] }>();
  let list: HTMLOListElement;

  // Shown with the winner on top, which is how people read a list.
  let shown = $derived(dragged?.rows ?? [...mods].reverse());

  // Followed on the window, not the handle: the row moves in the page as it
  // is dragged, which would end a pointer capture held by it.
  function drag(event: PointerEvent) {
    if (!dragged) return;
    const from = dragged.rows.findIndex((mod) => mod.id === dragged!.id);
    const middles = [...list.children].map((row) => {
      const box = row.getBoundingClientRect();
      return box.top + box.height / 2;
    });
    const to = middles.filter((middle, row) => row !== from && event.clientY > middle).length;
    if (to === from) return;
    const rows = [...dragged.rows];
    rows.splice(to, 0, ...rows.splice(from, 1));
    dragged = { id: dragged.id, rows };
  }

  function drop() {
    if (!dragged) return;
    const next = [...dragged.rows].reverse();
    dragged = undefined;
    if (next.some((mod, at) => mod.id !== mods[at].id)) onchange(next);
  }

  function toggle(mod: Mod) {
    onchange(mods.map((other) => (other.id === mod.id ? { ...other, enabled: !other.enabled } : other)));
  }

  /** Moves a mod `steps` places towards higher priority (negative: lower). */
  function move(mod: Mod, steps: number) {
    const from = mods.findIndex((other) => other.id === mod.id);
    const to = from + steps;
    if (to < 0 || to >= mods.length) return;
    const next = [...mods];
    next.splice(to, 0, ...next.splice(from, 1));
    onchange(next);
  }

  /** How many shared files a mod wins and loses. */
  function clashes(mod: Mod) {
    const involved = conflicts.filter((conflict) => conflict.mods.includes(mod.name));
    const lost = involved.filter((conflict) => conflict.mods.at(-1) !== mod.name).length;
    return { won: involved.length - lost, lost };
  }

  let rows = $derived(shown.map((mod) => ({ mod, clash: clashes(mod) })));
</script>

<svelte:window onpointermove={drag} onpointerup={drop} onpointercancel={drop} />

<ol bind:this={list}>
  {#each rows as { mod, clash }, row (mod.id)}
    <li class={{ off: !mod.enabled, lifted: dragged?.id === mod.id }} animate:flip={{ duration: 160 }}>
      <span
        class="grip"
        aria-hidden="true"
        onpointerdown={(event) => {
          event.preventDefault();
          dragged = { id: mod.id, rows: shown };
        }}>⠿</span
      >
      <button
        class="switch"
        role="switch"
        aria-checked={mod.enabled}
        aria-label={`Use ${mod.name}`}
        onclick={() => toggle(mod)}
      ></button>
      <span class="name">{mod.name}</span>
      {#if mod.enabled && clash.won}
        <span class="tag wins">wins {clash.won}</span>
      {/if}
      {#if mod.enabled && clash.lost}
        <span class="tag loses">loses {clash.lost}</span>
      {/if}
      <span class="tools">
        <button aria-label="Raise priority" disabled={row === 0} onclick={() => move(mod, 1)}>↑</button>
        <button aria-label="Lower priority" disabled={row === shown.length - 1} onclick={() => move(mod, -1)}
          >↓</button
        >
        <button class="remove" aria-label={`Remove ${mod.name}`} onclick={() => onremove(mod)}>×</button>
      </span>
    </li>
  {/each}
</ol>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    height: 3.25rem;
    padding: 0 0.6rem 0 0.5rem;
    margin-bottom: 0.4rem;
    background: var(--row);
    border: 1px solid var(--line);
    border-radius: 14px;
    transition:
      background 140ms var(--ease),
      box-shadow 140ms var(--ease);
  }

  li:hover {
    background: color-mix(in srgb, var(--row) 55%, var(--panel));
  }

  li.lifted {
    background: var(--panel);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.5);
  }

  .grip {
    padding: 0.5rem 0.15rem;
    color: var(--muted);
    cursor: grab;
    opacity: 0.45;
    /* Without this a touch drag scrolls the page instead. */
    touch-action: none;
    transition: opacity 140ms var(--ease);
  }

  li:hover .grip,
  li.lifted .grip {
    opacity: 1;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: color 140ms var(--ease);
  }

  li.off .name {
    color: var(--muted);
  }

  .tag {
    flex: none;
    padding: 0.2rem 0.6rem;
    border-radius: 999px;
    font-size: 0.72rem;
    font-weight: 700;
    white-space: nowrap;
  }

  .wins {
    background: color-mix(in srgb, var(--lilac) 16%, transparent);
    color: var(--lilac);
  }

  .loses {
    background: color-mix(in srgb, var(--amber) 14%, transparent);
    color: var(--amber);
  }

  .switch {
    position: relative;
    flex: none;
    width: 2.5rem;
    height: 1.45rem;
    border: 0;
    border-radius: 999px;
    background: color-mix(in srgb, var(--muted) 55%, var(--panel));
    cursor: pointer;
    transition: background 160ms var(--ease);
  }

  .switch::after {
    content: "";
    position: absolute;
    top: 0.2rem;
    left: 0.2rem;
    width: 1.05rem;
    height: 1.05rem;
    border-radius: 50%;
    background: var(--warm-white);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.4);
    transition: translate 160ms var(--ease);
  }

  .switch[aria-checked="true"] {
    background: var(--terracotta);
  }

  .switch[aria-checked="true"]::after {
    translate: 1.05rem 0;
  }

  /* Quiet until the row is pointed at or one of them has keyboard focus. */
  .tools {
    display: flex;
    margin-left: auto;
    opacity: 0;
    transition: opacity 140ms var(--ease);
  }

  li:hover .tools,
  .tools:focus-within {
    opacity: 1;
  }

  .tools button {
    width: 2rem;
    height: 2rem;
    border: 0;
    border-radius: 999px;
    background: none;
    color: var(--grey);
    font-size: 1rem;
    cursor: pointer;
  }

  .tools button:hover:not(:disabled) {
    background: var(--dusk);
    color: var(--pale);
  }

  .tools button:disabled {
    opacity: 0.25;
    cursor: default;
  }

  .tools .remove:hover:not(:disabled) {
    background: var(--rose);
    color: var(--obsidian);
  }
</style>
