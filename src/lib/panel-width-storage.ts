export interface PanelWidths {
  left: number;
  right: number;
}

export const MIN_PANEL_WIDTH = 200;
export const MAX_PANEL_WIDTH = 720;
export const DEFAULT_PANEL_WIDTH = 360;
const key = "panel-widths:v1";

function validWidth(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) &&
    value >= MIN_PANEL_WIDTH && value <= MAX_PANEL_WIDTH;
}

export function loadPanelWidths(storage: Storage): PanelWidths | null {
  const saved = storage.getItem(key);
  if (saved === null) return null;
  const value: unknown = JSON.parse(saved);
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("Invalid panel widths");
  const record = value as Record<string, unknown>;
  if (Object.keys(record).length !== 2 || !validWidth(record.left) || !validWidth(record.right)) {
    throw new Error("Invalid panel widths");
  }
  return { left: record.left, right: record.right };
}

export function savePanelWidths(storage: Storage, widths: PanelWidths): void {
  if (!validWidth(widths.left) || !validWidth(widths.right)) throw new Error("Invalid panel widths");
  storage.setItem(key, JSON.stringify(widths));
}
