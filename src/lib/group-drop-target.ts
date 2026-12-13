export interface DropPosition {
  x: number;
  y: number;
}

/** CSS viewport coordinates, suitable for a fixed, pointer-events:none marker. */
export interface DropMarkerRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

export type GroupDropTarget =
  | { kind: "group"; groupId: string; marker: DropMarkerRect }
  | { kind: "between"; beforePath: string | null; marker: DropMarkerRect }
  | { kind: "files"; marker: DropMarkerRect };

export type DropDestination =
  | { kind: "group"; groupId: string }
  | { kind: "between"; beforePath: string | null }
  | { kind: "files" };

export function destinationOf(target: GroupDropTarget): DropDestination {
  if (target.kind === "group") return { kind: "group", groupId: target.groupId };
  if (target.kind === "between") return { kind: "between", beforePath: target.beforePath };
  return { kind: "files" };
}

export interface GroupDropTargetOptions {
  /** Native Tauri drag/drop coordinates are physical pixels. */
  position: DropPosition;
  scale: number;
  /** The Files area which accepts external drops, including its empty drop zone. */
  area: HTMLElement | null | undefined;
  viewport?: HTMLElement | null;
  list?: HTMLElement | null;
  /** An explicit empty/compact drop zone always uses ordinary Files placement. */
  dropArea?: HTMLElement | null;
}

const sectionSelector = "[data-file-section]";
const insertionMargin = 8;
const markerHeight = 2;
type Bounds = Pick<DOMRect, "left" | "top" | "right" | "bottom">;

function containsPoint(bounds: Bounds, point: DropPosition): boolean {
  return point.x >= bounds.left && point.x < bounds.right &&
    point.y >= bounds.top && point.y < bounds.bottom;
}

function clippedRect(bounds: Bounds, clip: Bounds): DropMarkerRect | null {
  const left = Math.max(bounds.left, clip.left);
  const top = Math.max(bounds.top, clip.top);
  const right = Math.min(bounds.right, clip.right);
  const bottom = Math.min(bounds.bottom, clip.bottom);
  if (right <= left || bottom <= top) return null;
  return { left, top, width: right - left, height: bottom - top };
}

function firstPath(section: Element): string | null {
  const path = section.getAttribute("data-first-path");
  return path !== null && path.length > 0 ? path : null;
}

function sectionForElement(element: Element | null, list: HTMLElement): HTMLElement | null {
  const section = element?.closest<HTMLElement>(sectionSelector);
  return section?.parentElement === list ? section : null;
}

/**
 * Section wrappers must be direct children of list, in display order, with
 * data-file-section and data-first-path (the exact first path in that section).
 * Group wrappers additionally have data-group-id. Collapsed groups use the same
 * wrapper. No DOM changes, section scans, or retained geometry are performed.
 */
export function resolveGroupDropTarget(options: GroupDropTargetOptions): GroupDropTarget | null {
  const { position, scale, area, viewport, list, dropArea } = options;
  if (!area || !Number.isFinite(scale) || scale <= 0 ||
      !Number.isFinite(position.x) || !Number.isFinite(position.y)) return null;

  const point = { x: position.x / scale, y: position.y / scale };
  const document = area.ownerDocument;
  const hit = document.elementFromPoint(point.x, point.y);
  // This also prevents a dialog or another panel overlay from targeting Files.
  if (!hit || !area.contains(hit)) return null;

  const pageBounds: Bounds = {
    left: 0, top: 0,
    right: document.documentElement.clientWidth,
    bottom: document.documentElement.clientHeight,
  };
  function filesTarget(element: HTMLElement = area!): GroupDropTarget | null {
    const marker = clippedRect(element.getBoundingClientRect(), pageBounds);
    return marker ? { kind: "files", marker } : null;
  }
  if (dropArea?.contains(hit)) return filesTarget(dropArea);
  if (!viewport || !list || !viewport.contains(list) || !viewport.contains(hit)) return null;

  const viewportBounds = viewport.getBoundingClientRect();
  const visibleViewport = clippedRect(viewportBounds, pageBounds);
  if (!visibleViewport || !containsPoint(viewportBounds, point)) return null;
  const clip: Bounds = {
    left: visibleViewport.left,
    top: visibleViewport.top,
    right: visibleViewport.left + visibleViewport.width,
    bottom: visibleViewport.top + visibleViewport.height,
  };
  let section = sectionForElement(hit, list);

  // Margins between wrappers hit their parent, rather than either section.
  // A few bounded hit tests find the adjacent section without walking the list.
  if (!section && list.contains(hit)) {
    for (const offset of [2, 4, 8, 16]) {
      for (const y of [point.y - offset, point.y + offset]) {
        if (y < clip.top || y >= clip.bottom) continue;
        section = sectionForElement(document.elementFromPoint(point.x, y), list);
        if (section) break;
      }
      if (section) break;
    }
  }

  // Empty space above/below the rendered list needs only the corresponding
  // endpoint, even when many sections are scrolled outside the viewport.
  if (!section) {
    const last = list.lastElementChild;
    if (last?.matches(sectionSelector) && point.y >= last.getBoundingClientRect().bottom) {
      section = last as HTMLElement;
    } else {
      const first = list.firstElementChild;
      if (first?.matches(sectionSelector) && point.y < first.getBoundingClientRect().top) {
        section = first as HTMLElement;
      }
    }
  }
  if (!section || firstPath(section) === null) return filesTarget();

  const bounds = section.getBoundingClientRect();
  const groupId = section.getAttribute("data-group-id");
  const edge = Math.min(insertionMargin, (bounds.bottom - bounds.top) / 4);
  if (groupId && containsPoint(bounds, point) &&
      point.y > bounds.top + edge && point.y < bounds.bottom - edge) {
    const marker = clippedRect(bounds, clip);
    return marker ? { kind: "group", groupId, marker } : filesTarget();
  }

  const before = point.y < (bounds.top + bounds.bottom) / 2;
  const next = section.nextElementSibling;
  if (!before && next && (!next.matches(sectionSelector) || firstPath(next) === null)) return filesTarget();
  const beforePath = before ? firstPath(section) : next ? firstPath(next) : null;
  const y = before ? bounds.top : bounds.bottom;
  // Do not suggest a position whose boundary has scrolled out of view.
  if (y < clip.top || y > clip.bottom) return filesTarget();
  const left = Math.max(bounds.left, clip.left);
  const right = Math.min(bounds.right, clip.right);
  if (right <= left) return filesTarget();
  return {
    kind: "between",
    beforePath,
    marker: {
      left,
      top: Math.max(clip.top, Math.min(y - markerHeight / 2, clip.bottom - markerHeight)),
      width: right - left,
      height: Math.min(markerHeight, visibleViewport.height),
    },
  };
}
