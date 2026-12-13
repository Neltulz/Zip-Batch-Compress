<script lang="ts">
  import { createDroppable } from "@dnd-kit/svelte";
  import { CollisionPriority } from "@dnd-kit/abstract";
  import SortableItem from "./SortableItem.svelte";

  let { id, label, items, grid = false, externalOver = false }: { id: string; label: string; items: string[]; grid?: boolean; externalOver?: boolean } = $props();
  // Prefer individual items when their drop targets overlap this container.
  const container = createDroppable({ get id() { return id; }, accept: "item", collisionPriority: CollisionPriority.Low });
</script>

<section id={`drop-column-${id}`} class:over={container.isDropTarget || externalOver} class:grid {@attach container.attach} aria-label={label}>
  <h3>{label}</h3>
  <ul>
    {#each items as item, index (item)}
      <SortableItem id={item} {index} group={id} />
    {/each}
  </ul>
  {#if items.length === 0}<p>Drop an item here</p>{/if}
</section>

<style>
  section { flex: 1; min-width: 200px; padding: 12px; background: var(--panel); border: 2px solid transparent; border-radius: 8px; min-height: 150px; }
  section.over { border-color: var(--accent); }
  h3 { font-size: 1rem; margin: 0 0 12px; }
  ul { margin: 0; padding: 0; }
  .grid ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: 4px; }
  p { color: var(--muted); }
</style>
