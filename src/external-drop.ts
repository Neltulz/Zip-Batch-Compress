import type { DragDropEvent } from "@tauri-apps/api/webview";

/** Handles native Tauri events only; internal pointer drags never enter this path. */
export function handleExternalDrop(
  payload: DragDropEvent,
  setHovering: (hovering: boolean) => void,
  setPaths: (paths: string[]) => void,
): void {
  switch (payload.type) {
    case "enter":
    case "over":
      setHovering(true);
      break;
    case "drop":
      setPaths(payload.paths);
      setHovering(false);
      break;
    case "leave":
      setHovering(false);
      break;
  }
}
