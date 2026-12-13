import "../overlays.css";
import { AlertDialog } from "bits-ui";

export const Root = AlertDialog.Root;
export const Trigger = AlertDialog.Trigger;
export const Title = AlertDialog.Title;
export const Description = AlertDialog.Description;
export const Action = AlertDialog.Action;
export const Cancel = AlertDialog.Cancel;
export const Portal = AlertDialog.Portal;
export const Overlay = AlertDialog.Overlay;
export { default as Content } from "./Content.svelte";
export { AlertDialog as Primitive } from "bits-ui";
