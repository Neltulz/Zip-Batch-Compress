# Navigation components

```svelte
<script lang="ts">
  import { Separator, Tabs, Popover, Toolbar } from './lib/components/ui/navigation';
  let tab = $state('general');
  let alignment = $state('left');
  let optionsOpen = $state(false);
</script>

<Tabs.Root bind:value={tab}>
  <Tabs.List aria-label="Settings sections">
    <Tabs.Trigger value="general">General</Tabs.Trigger>
    <Tabs.Trigger value="appearance">Appearance</Tabs.Trigger>
  </Tabs.List>
  <Tabs.Content value="general">General settings go here.</Tabs.Content>
  <Tabs.Content value="appearance">Appearance settings go here.</Tabs.Content>
</Tabs.Root>

<Separator.Root decorative />

<Toolbar.Root aria-label="Text actions">
  <Toolbar.Button onclick={() => console.log('Example action')}>Preview</Toolbar.Button>
  <Toolbar.Separator orientation="vertical" decorative />
  <Toolbar.Group type="single" bind:value={alignment} aria-label="Alignment">
    <Toolbar.GroupItem value="left">Left</Toolbar.GroupItem>
    <Toolbar.GroupItem value="center">Center</Toolbar.GroupItem>
    <Toolbar.GroupItem value="right">Right</Toolbar.GroupItem>
  </Toolbar.Group>
</Toolbar.Root>

<Popover.Root bind:open={optionsOpen}>
  <Popover.Trigger>Options</Popover.Trigger>
  <Popover.Content aria-label="Display options">
    <p>Put named controls or contextual information here.</p>
    <Popover.Close>Done</Popover.Close>
    <Popover.Arrow />
  </Popover.Content>
</Popover.Root>
```

Import an individual namespace with, for example,
`import * as Tabs from './lib/components/ui/navigation/tabs'`. Every namespace
also exports prop types and `Primitive`, the original Bits UI namespace.

- **Separator:** `Root` supports `orientation="horizontal"` or `"vertical"`.
  Use `decorative` for a purely visual divider. Leave it false for a semantic
  separator. A vertical divider stretches in a flex/grid row and has a minimum
  height; set a consumer class for a specific height.
- **Tabs:** provide matching trigger/content values and an initial root value.
  `bind:value`, disabled triggers, `orientation`, `loop`, and
  `activationMode="manual"` retain Bits behavior. Arrow keys move between
  triggers; manual mode requires Enter or Space to select. Keep panels mounted
  so draft form state survives switching tabs; saving remains the feature's job.
- **Toolbar:** `Root` has arrow-key navigation and `loop`/`orientation` options.
  Use `Button`, `Link href`, `Group type="single"` with a string value, or
  `Group type="multiple"` with a string array. `GroupItem value` preserves the
  primitive's selected-state semantics. Give toolbars and groups meaningful
  names; give icon-only controls an `aria-label`. Set separator orientation
  explicitly to match the toolbar layout.
- **Popover:** `Content` automatically portals, adds collision padding and
  forwards `bind:ref`, focus callbacks, snippets, `class`, `style`, and the
  remaining Bits props. Its default dialog role needs an accessible name through
  `aria-label` or `aria-labelledby`. Escape/outside interaction and focus return
  remain owned by Bits. Use `portal={{ disabled: true }}` to render inline, or
  `portal={{ to: element }}` for a custom target. Do not wrap the styled content
  in another portal. `Overlay` is optional and must be explicitly composed;
  `ContentStatic` and `Primitive.Content` require your own portal when needed.
  With `forceMount`, the consumer owns closed-state visibility.

Use `child` snippets to compose behavior onto an existing element; spread all
provided props and avoid nested buttons. Keep toolbar actions in `Toolbar.Button`
or `Toolbar.GroupItem` when their roving keyboard behavior is needed. No custom
key handlers or drag behavior are added by these wrappers.

Styles use the existing light/dark theme variables, text sizes of at least
`1rem` (12px with this app's root), and visible keyboard focus indicators.
Low-specificity selectors allow consumer classes to customize the defaults.
`--ui-popover-z` changes the popover layer without changing other overlays.

Validation is static source/declaration inspection only. No build, tests,
typecheck, formatting, application execution, or GUI inspection was performed.
