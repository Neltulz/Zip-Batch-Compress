<script lang="ts">
  import { createSortable } from "@dnd-kit/svelte/sortable";

  let { id, index, group }: { id: string; index: number; group: string } = $props();
  const item = createSortable({
    get id() { return id; },
    get index() { return index; },
    get group() { return group; },
    type: "item",
    accept: "item",
  });
</script>

<li {@attach item.attach} class:dragging={item.isDragging}>
  <button type="button" {@attach item.attachHandle} aria-label={`Move ${id}`} title="Drag to move; use Space and arrow keys for keyboard dragging">&#x2630;</button>
  <span>{id}</span>
</li>

<style>
  li { display: flex; align-items: center; gap: 10px; padding: 8px; margin: 6px 0; background: var(--surface); border: 1px solid var(--border); border-radius: 6px; list-style: none; }
  li.dragging { opacity: 0.45; }
  span { min-width: 0; overflow-wrap: anywhere; }
  button { cursor: grab; touch-action: none; padding: 5px 8px; border: 1px solid var(--border); border-radius: 4px; background: var(--handle); color: var(--text); font: inherit; }
  button:active { cursor: grabbing; }
  button:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
</style>
