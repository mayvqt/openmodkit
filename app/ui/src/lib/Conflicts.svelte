<script lang="ts">
  import type { Conflict } from "./api";

  let { conflicts }: { conflicts: Conflict[] } = $props();

  /** Each path in two parts: the folders, quiet, and the file's own name. */
  let rows = $derived(
    conflicts.map(({ path, mods }) => {
      const at = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1;
      return { path, folder: path.slice(0, at), file: path.slice(at), winner: mods.at(-1), losers: mods.slice(0, -1) };
    }),
  );
</script>

<details>
  <summary>
    <span class="count">{conflicts.length}</span>
    {conflicts.length === 1 ? "file is" : "files are"} changed by more than one mod
  </summary>
  <ul>
    {#each rows as row (row.path)}
      <li>
        <code><span>{row.folder}</span>{row.file}</code>
        <p><b>{row.winner}</b> wins over {row.losers.join(", ")}</p>
      </li>
    {/each}
  </ul>
</details>

<style>
  details {
    margin-top: 1.4rem;
    border: 1px solid var(--line);
    border-radius: 14px;
    font-size: 0.85rem;
  }

  summary {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.8rem 1rem;
    color: var(--grey);
    font-weight: 600;
    cursor: pointer;
    list-style: none;
  }

  summary::after {
    content: "›";
    margin-left: auto;
    font-size: 1.1rem;
    transition: rotate 160ms var(--ease);
  }

  details[open] summary::after {
    rotate: 90deg;
  }

  .count {
    min-width: 1.5rem;
    padding: 0.1rem 0.4rem;
    box-sizing: border-box;
    border-radius: 999px;
    background: color-mix(in srgb, var(--amber) 16%, transparent);
    color: var(--amber);
    font-weight: 800;
    text-align: center;
  }

  ul {
    margin: 0;
    padding: 0 1rem;
    list-style: none;
  }

  li {
    padding: 0.7rem 0;
    border-top: 1px solid var(--line);
  }

  code {
    font-family: ui-monospace, "JetBrains Mono", monospace;
    font-size: 0.8rem;
    overflow-wrap: anywhere;
    user-select: text;
  }

  code span {
    color: var(--muted);
  }

  p {
    margin: 0.25rem 0 0;
    color: var(--grey);
  }

  b {
    color: var(--lilac);
    font-weight: 700;
  }
</style>
