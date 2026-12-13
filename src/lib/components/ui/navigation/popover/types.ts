import type { Popover } from "bits-ui";

export type ContentProps = Popover.ContentProps & {
  portal?: Omit<Popover.PortalProps, "children">;
};
