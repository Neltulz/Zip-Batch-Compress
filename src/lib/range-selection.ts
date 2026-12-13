/**
 * Applies the clicked checkbox state to an inclusive range in visible display
 * order, preserving selections outside that range. An unavailable anchor falls
 * back to the clicked item; an unavailable clicked item leaves selection alone.
 * The caller owns Shift detection and keeps the anchor between range clicks.
 */
export function applyRangeSelection(
  orderedIds: readonly string[],
  selectedIds: readonly string[],
  anchorId: string | null | undefined,
  clickedId: string,
  checked: boolean,
): string[] {
  const next = new Set(selectedIds);
  const clickedIndex = orderedIds.indexOf(clickedId);
  if (clickedIndex < 0) return [...next];

  const anchorIndex = anchorId == null ? -1 : orderedIds.indexOf(anchorId);
  const start = anchorIndex < 0 ? clickedIndex : Math.min(anchorIndex, clickedIndex);
  const end = anchorIndex < 0 ? clickedIndex : Math.max(anchorIndex, clickedIndex);
  for (const id of orderedIds.slice(start, end + 1)) {
    if (checked) next.add(id);
    else next.delete(id);
  }
  return [...next];
}
