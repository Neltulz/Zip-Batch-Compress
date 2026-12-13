export interface PanelResizeOptions {
  value: number;
  min: number;
  max: number;
  direction: 1 | -1;
  onChange: (value: number) => void;
  onCommit?: (value: number) => void;
}

/** Resize a panel from a focusable vertical separator. */
export function panelResize(node: HTMLElement, initial: PanelResizeOptions) {
  let options = initial;
  let pointerId: number | null = null;
  let startX = 0;
  let startValue = 0;
  let pendingValue = 0;
  let frame = 0;
  let previousCursor = "";
  let previousSelection = "";

  const clamp = (value: number) => Math.min(options.max, Math.max(options.min, Math.round(value)));
  function flush() {
    frame = 0;
    options.onChange(pendingValue);
  }
  function move(event: PointerEvent) {
    if (event.pointerId !== pointerId) return;
    pendingValue = clamp(startValue + (event.clientX - startX) * options.direction);
    if (!frame) frame = requestAnimationFrame(flush);
    event.preventDefault();
  }
  function finish(cancelled: boolean) {
    if (pointerId === null) return;
    const captured = pointerId;
    pointerId = null;
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    options.onChange(cancelled ? startValue : pendingValue);
    if (node.hasPointerCapture(captured)) node.releasePointerCapture(captured);
    document.body.style.cursor = previousCursor;
    document.body.style.userSelect = previousSelection;
    delete node.dataset.resizing;
    window.removeEventListener("blur", cancel);
    window.removeEventListener("keydown", escape, true);
    if (!cancelled) options.onCommit?.(pendingValue);
  }
  function cancel() { finish(true); }
  function escape(event: KeyboardEvent) {
    if (event.key === "Escape") { event.preventDefault(); finish(true); }
  }
  function down(event: PointerEvent) {
    if (pointerId !== null || event.button !== 0 || !event.isPrimary) return;
    event.preventDefault();
    pointerId = event.pointerId;
    startX = event.clientX;
    startValue = options.value;
    pendingValue = startValue;
    previousCursor = document.body.style.cursor;
    previousSelection = document.body.style.userSelect;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";
    node.dataset.resizing = "true";
    node.focus();
    node.setPointerCapture(event.pointerId);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", escape, true);
  }
  function up(event: PointerEvent) {
    if (event.pointerId !== pointerId) return;
    pendingValue = clamp(startValue + (event.clientX - startX) * options.direction);
    finish(event.type !== "pointerup");
  }
  function lost() { finish(true); }
  function keydown(event: KeyboardEvent) {
    let next: number;
    if (event.key === "Home") next = options.min;
    else if (event.key === "End") next = options.max;
    else if (event.key === "ArrowLeft") next = options.value - (event.shiftKey ? 50 : 10) * options.direction;
    else if (event.key === "ArrowRight") next = options.value + (event.shiftKey ? 50 : 10) * options.direction;
    else return;
    event.preventDefault();
    next = clamp(next);
    options.onChange(next);
    options.onCommit?.(next);
  }
  node.addEventListener("pointerdown", down);
  node.addEventListener("pointermove", move);
  node.addEventListener("pointerup", up);
  node.addEventListener("pointercancel", up);
  node.addEventListener("lostpointercapture", lost);
  node.addEventListener("keydown", keydown);
  return {
    update(next: PanelResizeOptions) { options = next; },
    destroy() {
      // Preserve the latest drag position when a component is replaced by HMR.
      finish(false);
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", up);
      node.removeEventListener("lostpointercapture", lost);
      node.removeEventListener("keydown", keydown);
    },
  };
}
