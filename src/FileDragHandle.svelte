<script module lang="ts">
  export const FILE_DRAG_TYPE = "files-item";

  export interface FileDragData {
    kind: typeof FILE_DRAG_TYPE;
    path: string;
  }
</script>

<script lang="ts">
  import { createDraggable } from "@dnd-kit/svelte";
  import GripVertical from "@lucide/svelte/icons/grip-vertical";

  let { path, disabled = false }: { path: string; disabled?: boolean } = $props();

  const draggable = createDraggable<FileDragData>({
    get id() { return `files-item:${path}`; },
    type: FILE_DRAG_TYPE,
    get data(): FileDragData { return { kind: FILE_DRAG_TYPE, path }; },
    get disabled() { return disabled; },
  });
</script>

<button
  type="button"
  class="file-drag-handle"
  class:dragging={draggable.isDragging}
  {disabled}
  aria-label={`Move ${path}`}
  data-info-tooltip="Drag to move; use Space, arrow keys, and Space to drop"
  {@attach draggable.attach}
  {@attach draggable.attachHandle}
>
  <GripVertical size="1em" aria-hidden="true" />
</button>

<style>
  .file-drag-handle { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 1.75rem; align-self: stretch; padding: 0; border: 0; border-radius: 0.333rem; background: transparent; color: var(--muted); cursor: grab; touch-action: none; user-select: none; }
  .file-drag-handle:hover { color: var(--text); background: var(--surface); }
  .file-drag-handle:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .file-drag-handle:active, .file-drag-handle.dragging { cursor: grabbing; }
  .file-drag-handle.dragging { pointer-events: none; }
  .file-drag-handle:disabled { cursor: default; opacity: 0.45; }
</style>
