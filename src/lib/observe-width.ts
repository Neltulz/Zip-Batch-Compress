const callbacks = new Map<Element, (width: number) => void>();
let observer: ResizeObserver | undefined;

/** Share one observer across labels rather than adding a window listener per item. */
export function observeWidth(element: Element, callback: (width: number) => void): () => void {
  if (!observer) observer = new ResizeObserver((entries) => {
    for (const entry of entries) callbacks.get(entry.target)?.(entry.contentRect.width);
  });
  callbacks.set(element, callback);
  observer.observe(element);
  return () => {
    callbacks.delete(element);
    observer?.unobserve(element);
    if (!callbacks.size) { observer?.disconnect(); observer = undefined; }
  };
}
