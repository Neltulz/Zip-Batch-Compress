<script lang="ts">
  import { onMount } from "svelte";
  import type { DropColumn } from "./drop-zones";
  import { loadLists, saveLists, type SortableLists } from "./sortable-storage";
  import { DragDropProvider, PointerSensor, KeyboardSensor } from "@dnd-kit/svelte";
  import { move } from "@dnd-kit/helpers";
  import type { ComponentProps } from "svelte";
  import SortableList from "./SortableList.svelte";

  let { externalColumn = null }: { externalColumn?: DropColumn | null } = $props();
  type Lists = SortableLists;
  type Props = ComponentProps<typeof DragDropProvider>;
  let lists = $state<Lists>({ left: ["Item 1", "Item 2", "Item 3"], right: ["Item 4", "Item 5"] });
  let snapshot: Lists = { left: [], right: [] };
  const sensors = [PointerSensor, KeyboardSensor];
  let storageError = $state("");
  onMount(() => {
    try { lists = loadLists(localStorage) ?? lists; }
    catch { storageError = "Could not restore the saved list order."; }
  });

  export function appendPaths(column: DropColumn, paths: string[]) {
    const uniquePaths = [...new Set(paths)];
    const dropped = new Set(uniquePaths);
    const other: DropColumn = column === "left" ? "right" : "left";
    const existing = new Set(lists[column]);
    lists = {
      ...lists,
      [other]: lists[other].filter((item) => !dropped.has(item)),
      [column]: [...lists[column], ...uniquePaths.filter((path) => !existing.has(path))],
    };
    try { saveLists(localStorage, lists); storageError = ""; }
    catch { storageError = "Could not save the list order."; }
  }

  const onDragStart: NonNullable<Props["onDragStart"]> = () => {
    snapshot = { left: [...lists.left], right: [...lists.right] };
  };
  const onDragOver: NonNullable<Props["onDragOver"]> = (event) => {
    lists = move(lists, event);
  };
  const onDragEnd: NonNullable<Props["onDragEnd"]> = (event) => {
    if (event.canceled) { lists = snapshot; return; }
    try { saveLists(localStorage, lists); storageError = ""; }
    catch { storageError = "Could not save the list order."; }
  };
</script>

<section class="sortable-area" aria-labelledby="sortable-title">
  <h2 id="sortable-title">Internal drag and drop</h2>
  <p>Use a handle to reorder items or move them between lists. Keyboard: focus a handle, press Space, use arrow keys, then press Space to drop or Escape to cancel.</p>
  {#if storageError}<p role="alert">{storageError}</p>{/if}
  <DragDropProvider {sensors} {onDragStart} {onDragOver} {onDragEnd}>
    <div class="lists">
      <SortableList id="left" label="Left drop zone" items={lists.left} externalOver={externalColumn === "left"} />
      <SortableList id="right" label="Right drop zone (grid)" items={lists.right} externalOver={externalColumn === "right"} grid />
    </div>
  </DragDropProvider>
</section>

<style>
  .sortable-area { margin-top: 32px; }
  h2 { font-size: 1.15rem; }
  p { color: var(--muted); }
  .lists { display: flex; flex-wrap: wrap; gap: 12px; }
</style>
