import "./command.css";
import { Command } from "bits-ui";

// Keep Bits UI's bindings, child snippets, callbacks and instance APIs intact.
export const Root = Command.Root;
export const Input = Command.Input;
export const List = Command.List;
export const Viewport = Command.Viewport;
export const Empty = Command.Empty;
export const Group = Command.Group;
export const GroupHeading = Command.GroupHeading;
export const GroupItems = Command.GroupItems;
export const Item = Command.Item;
export const LinkItem = Command.LinkItem;
export const Separator = Command.Separator;
export const Loading = Command.Loading;
export { Command as Primitive } from "bits-ui";

export type RootProps = Command.RootProps;
export type InputProps = Command.InputProps;
export type ListProps = Command.ListProps;
export type ViewportProps = Command.ViewportProps;
export type EmptyProps = Command.EmptyProps;
export type GroupProps = Command.GroupProps;
export type GroupHeadingProps = Command.GroupHeadingProps;
export type GroupItemsProps = Command.GroupItemsProps;
export type ItemProps = Command.ItemProps;
export type LinkItemProps = Command.LinkItemProps;
export type SeparatorProps = Command.SeparatorProps;
export type LoadingProps = Command.LoadingProps;
