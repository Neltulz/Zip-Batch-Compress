# Overlay and disclosure components

Import namespaces from `./lib/components/ui/overlays`, or import a single folder
with `import * as Dialog from './lib/components/ui/overlays/dialog'`.

The wrappers preserve Bits UI's typed props, callback names, Svelte snippets,
bindable root state, keyboard navigation, and focus management. `Content` and
`SubContent` automatically portal to the document body, avoid viewport edges,
and forward `bind:ref`. Supply `portal={{ disabled: true }}` to render inline or
`portal={{ to: element }}` to use another target. Don't add another `Portal`
around these wrappers. `Primitive` exposes the original Bits namespace for
fully custom composition; `ContentStatic` variants also require manual portals.

## Menus

```svelte
<script lang="ts">
  import { Menubar } from './lib/components/ui/overlays';
  let theme = $state('system');
</script>

<Menubar.Root aria-label="Application menu">
  <Menubar.Menu>
    <Menubar.Trigger>View</Menubar.Trigger>
    <Menubar.Content>
      <Menubar.Group>
        <Menubar.GroupHeading>Theme</Menubar.GroupHeading>
        <Menubar.RadioGroup bind:value={theme}>
          <Menubar.RadioItem value="system">System default</Menubar.RadioItem>
          <Menubar.RadioItem value="light">Light</Menubar.RadioItem>
          <Menubar.RadioItem value="dark">Dark</Menubar.RadioItem>
        </Menubar.RadioGroup>
      </Menubar.Group>
    </Menubar.Content>
  </Menubar.Menu>
</Menubar.Root>
```

`DropdownMenu` uses `Root > Trigger + Content` without `Menu`; `ContextMenu`
uses the same structure with `Trigger` around the target region. Give a context
target `tabindex={0}` and a clear accessible name for keyboard access. All three
offer `Item onSelect={handler}`, `Separator`, `Group`, `GroupHeading`,
`CheckboxItem bind:checked`, `CheckboxGroup bind:value`, `RadioGroup bind:value`,
and `RadioItem value`. Use `Sub > SubTrigger + SubContent` for nested menus.
Checkboxes, radio items and submenu triggers have automatic visual indicators.
Use `closeOnSelect={false}` when an item should leave its menu open.

## Dialogs

```svelte
<script lang="ts">
  import { Dialog } from './lib/components/ui/overlays';
  let open = $state(false);
</script>

<Dialog.Root bind:open>
  <Dialog.Trigger>Open settings</Dialog.Trigger>
  <Dialog.Content>
    <Dialog.Title>Settings</Dialog.Title>
    <Dialog.Description>Change display preferences.</Dialog.Description>
    <!-- Form controls go here. Keep draft values local until Save. -->
    <div class="ui-dialog-actions"><Dialog.Close>Close</Dialog.Close></div>
  </Dialog.Content>
</Dialog.Root>
```

`AlertDialog` uses the same structure with `Cancel` and `Action` in place of
`Close`. Always supply a meaningful `Title` and `Description`, and explicit
action text. `Action` is a confirmation button; the consuming feature owns its
operation, pending state and error handling. For asynchronous actions, manage
the controlled `open` state and callback behavior according to the operation.
Never put destructive work in an automatic dialog-open callback.

Dialog content includes its own overlay. Optional `overlay={{ class: '...' }}`,
`showOverlay={false}`, and `portal` props customize composition. Original
`Overlay` and `Portal` exports are available for use with `Primitive.Content`.
If using `forceMount`, the consumer owns visibility while closed.

## Tooltip, progress and accordion

```svelte
<script lang="ts">
  import { Tooltip, Progress, Accordion } from './lib/components/ui/overlays';
</script>

<Tooltip.Provider delayDuration={500}>
  <Tooltip.Root>
    <Tooltip.Trigger aria-label="Help">?</Tooltip.Trigger>
    <Tooltip.Content>Choose a theme for this device.</Tooltip.Content>
  </Tooltip.Root>
</Tooltip.Provider>

<Progress.Root value={42} aria-label="Import progress" />
<Progress.Root value={null} aria-label="Loading items" />

<Accordion.Root type="single">
  <Accordion.Item value="details">
    <Accordion.Header level={3}>
      <Accordion.Trigger>Details</Accordion.Trigger>
    </Accordion.Header>
    <Accordion.Content>Additional information.</Accordion.Content>
  </Accordion.Item>
</Accordion.Root>
```

Place one tooltip `Provider` around a group of tooltips. Supply meaningful names
on icon-only triggers. Tooltip text should supplement an accessible name, and
should contain no interactive controls. Use `child` snippets to attach trigger
behavior to an existing button without nesting buttons.

Progress accepts `min`, `max`, a numeric `value`, or `null` for indeterminate
work. Both its fill and ARIA value are clamped to the numeric range. Invalid
ranges fall back to 0–100; nonfinite values show indeterminate work. Custom
`children` replace the fill;
the original `child` snippet supports a fully custom root. Indeterminate
animation respects reduced motion. Accordion supports `type="single"` or
`type="multiple"`, `bind:value`, and disabled items through Bits UI.

All default text is at least `1rem` (12 CSS pixels with this app's root font).
Styles use the existing light/dark theme variables and low-specificity data
selectors. Consumer classes can override defaults. Optional utility classes:
`ui-dialog-actions`, `ui-menu-shortcut`, and `ui-destructive`. Layer defaults can
be adjusted with `--ui-menu-z`, `--ui-dialog-z`, and `--ui-tooltip-z`.
