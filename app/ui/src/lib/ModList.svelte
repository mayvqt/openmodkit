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
  let list: HTMLUListElement;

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

  /** What the mod loses or wins, in words. */
  function clashes(mod: Mod): string {
    const involved = conflicts.filter((conflict) => conflict.mods.includes(mod.name));
    if (!involved.length) return "";
    const lost = involved.filter((conflict) => conflict.mods.at(-1) !== mod.name).length;
    const won = involved.length - lost;
    return [won && `overrides ${won}`, lost && `overridden in ${lost}`].filter(Boolean).join(", ");
  }
</script>

<svelte:window onpointermove={drag} onpointerup={drop} onpointercancel={drop} />

<ul bind:this={list}>
  {#each shown as mod, row (mod.id)}
    <li class={{ off: !mod.enabled, lifted: dragged?.id === mod.id }} animate:flip={{ duration: 120 }}>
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
      {#if mod.enabled && clashes(mod)}
        <span class="clash">{clashes(mod)}</span>
      {/if}
      <button class="icon" aria-label="Raise priority" disabled={row === 0} onclick={() => move(mod, 1)}>↑</button>
      <button
        class="icon"
        aria-label="Lower priority"
        disabled={row === shown.length - 1}
        onclick={() => move(mod, -1)}>↓</button
      >
      <button class="icon remove" aria-label={`Remove ${mod.name}`} onclick={() => onremove(mod)}>✕</button>
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.65rem 0.9rem;
    margin-bottom: 0.4rem;
    background: var(--panel);
    border-radius: 10px;
  }

  li.lifted {
    background: var(--dusk);
  }

  .grip {
    color: var(--muted);
    cursor: grab;
    /* Without this a touch drag scrolls the page instead. */
    touch-action: none;
    user-select: none;
  }

  li.off .name {
    color: var(--muted);
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .clash {
    font-size: 0.75rem;
    color: var(--amber);
  }

  .switch {
    position: relative;
    flex: none;
    width: 2.4rem;
    height: 1.35rem;
    border: 0;
    border-radius: 999px;
    background: var(--muted);
    cursor: pointer;
    transition: background 120ms;
  }

  .switch::after {
    content: "";
    position: absolute;
    top: 0.175rem;
    left: 0.2rem;
    width: 1rem;
    height: 1rem;
    border-radius: 50%;
    background: var(--warm-white);
    transition: translate 120ms;
  }

  .switch[aria-checked="true"] {
    background: var(--terracotta);
  }

  .switch[aria-checked="true"]::after {
    translate: 1rem 0;
  }

  .icon {
    width: 1.8rem;
    height: 1.8rem;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--grey);
    font: inherit;
    cursor: pointer;
  }

  .icon:hover:not(:disabled) {
    background: var(--dusk);
    color: var(--pale);
  }

  .icon:disabled {
    opacity: 0.25;
    cursor: default;
  }

  .remove:hover:not(:disabled) {
    background: var(--rose);
    color: var(--obsidian);
  }

  button:focus-visible {
    outline: 2px solid var(--lilac);
    outline-offset: 2px;
  }
</style>
