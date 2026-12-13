import "../overlays.css";
import { Tooltip } from "bits-ui";

export const Provider = Tooltip.Provider;
export const Root = Tooltip.Root;
export const Trigger = Tooltip.Trigger;
export const Arrow = Tooltip.Arrow;
export const Portal = Tooltip.Portal;
export const ContentStatic = Tooltip.ContentStatic;
export const createTether = Tooltip.createTether;
export { default as Content } from "./Content.svelte";
export { Tooltip as Primitive } from "bits-ui";
