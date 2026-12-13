export type DropColumn = "left" | "right";
type Point = { x: number; y: number };
type Bounds = Pick<DOMRect, "left" | "top" | "right" | "bottom">;

export function columnAtPoint(point: Point, scale: number, bounds?: Bounds): DropColumn | null {
  if (!bounds || !Number.isFinite(scale) || scale <= 0) return null;
  const x = point.x / scale;
  const y = point.y / scale;
  if (x < bounds.left || x >= bounds.right || y < bounds.top || y >= bounds.bottom) return null;
  return x < bounds.left + (bounds.right - bounds.left) / 2 ? "left" : "right";
}
