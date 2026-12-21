<script lang="ts">
  import type { Conflict } from "./api";

  let { conflicts }: { conflicts: Conflict[] } = $props();
</script>

<details>
  <summary>{conflicts.length} {conflicts.length === 1 ? "file is" : "files are"} changed by more than one mod</summary>
  <ul>
    {#each conflicts as conflict (conflict.path)}
      <li>
        <code>{conflict.path}</code>
        <span>{conflict.mods.at(-1)} wins over {conflict.mods.slice(0, -1).join(", ")}</span>
      </li>
    {/each}
  </ul>
</details>

<style>
  details {
    margin-top: 1.25rem;
    color: var(--grey);
    font-size: 0.85rem;
  }

  summary {
    cursor: pointer;
    color: var(--amber);
  }

  ul {
    margin: 0.75rem 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    padding: 0.5rem 0;
    border-top: 1px solid var(--panel);
  }

  code {
    color: var(--warm-white);
    overflow-wrap: anywhere;
  }
</style>
