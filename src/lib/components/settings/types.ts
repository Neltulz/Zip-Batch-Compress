import type { Snippet } from "svelte";

/** Apply these IDs to the control's aria-labelledby / aria-describedby. */
export interface SettingControlContext {
  labelId: string;
  descriptionId: string | undefined;
}

export interface SettingPresentation {
  label: string;
  description?: string;
  /** Decorative, non-interactive content. */
  icon?: Snippet;
}

export type SettingRowProps = SettingPresentation & {
  id?: string;
  class?: string;
} & (
  | {
      variant?: "default";
      control?: Snippet<[SettingControlContext]>;
      children?: Snippet;
      info?: string;
      onReset?: () => void;
      isDefault?: boolean;
      href?: never;
      onNavigate?: never;
      disabled?: never;
    }
  | {
      variant: "navigation";
      control?: never;
      children?: never;
      info?: never;
      onReset?: never;
      isDefault?: never;
      disabled?: boolean;
    } & (
      | { href: string; onNavigate?: never }
      | { href?: never; onNavigate: () => void }
    )
);

export interface SettingGroupProps {
  title?: string;
  description?: string;
  id?: string;
  class?: string;
  onReset?: () => void;
  isDefault?: boolean;
  children: Snippet;
}

export interface SettingExpanderProps extends SettingPresentation {
  id?: string;
  class?: string;
  open?: boolean;
  /** Disables expansion; controls supplied by the caller manage their own disabled state. */
  disabled?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Rendered beside the trigger, never inside its button. */
  control?: Snippet<[SettingControlContext]>;
  children: Snippet;
}
