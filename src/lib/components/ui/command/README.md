# Command

Import with `import * as Command from './lib/components/ui/command'`.
These are the installed Bits UI 2.24.1 primitives with shared theme styles;
their typed props, snippets, callbacks, `bind:ref`, `bind:this`, and root instance
methods are preserved. `Primitive` exposes the original Bits namespace.

```svelte
<script lang="ts">
  import * as Command from './lib/components/ui/command';
  let query = $state('');
  let selected = $state('');
  let choice = $state('');
</script>

<Command.Root label="Find a display setting" bind:value={selected} loop>
  <Command.Input bind:value={query} placeholder="Search settings…" />
  <Command.List aria-label="Display settings">
    <Command.Empty>No matching settings.</Command.Empty>
    <Command.Viewport>
      <Command.Group value="appearance">
        <Command.GroupHeading>Appearance</Command.GroupHeading>
        <Command.GroupItems>
          <Command.Item value="theme" keywords={['light', 'dark']}
            onSelect={() => { choice = 'Theme'; }}>Theme</Command.Item>
          <Command.Item value="density" disabled>Density — coming later</Command.Item>
        </Command.GroupItems>
      </Command.Group>
      <Command.Separator />
      <Command.LinkItem value="help" href="/help">Help</Command.LinkItem>
    </Command.Viewport>
  </Command.List>
</Command.Root>
<p aria-live="polite">{choice ? `Selected ${choice}` : ''}</p>
```

`Root bind:value` tracks the highlighted item; `Input bind:value` tracks the
search query. Run an action with `Item onSelect`, which covers keyboard and
pointer activation. Give items and groups stable, unique `value` strings.
Use `keywords` for additional matches. The default filter ranks results;
`filter={(value, search, keywords) => score}` accepts scores from 0 to 1.
With `shouldFilter={false}`, the consuming feature must render matching items
itself. Do not treat a changed highlight as an executed action.

Give `Root` a meaningful `label` (Bits associates its hidden label with the
combobox), and give `List` an `aria-label`. Place `GroupHeading` and `GroupItems`
inside each `Group` so the options have an associated group name. Keep the
input in the same root as its list. Always put items inside `List > Viewport`:
the installed Bits version uses that viewport for item sorting, active-item
lookup, and the input's `aria-controls` relationship. Arrow keys navigate, Enter activates,
and `loop` allows wrapping. Bits also offers `vimBindings`,
`disablePointerSelection`, and `disableInitialScroll`.

Keep item contents non-interactive: use `Item` for an action and `LinkItem`
for a destination instead of putting buttons, links, checkboxes, or inputs
inside an option. Decorative icons and shortcut hints should be `aria-hidden`.
The optional `ui-command-shortcut` class aligns a text hint at the right;
the class does not register a keyboard shortcut.

For asynchronous results, own request cancellation and error handling in the
consuming feature, set `aria-busy={loading}` on `List`, and conditionally render
`Loading aria-label="Searching"` outside the listbox (optionally
`progress={percent}`). Hide `Empty`
while loading and show a meaningful error with a retry control outside the
listbox. `Loading` supplies progressbar semantics; it does not fetch anything.
Set `--ui-command-list-max-height` on the root to adjust the scroll limit.

## Inside a dialog

Compose with the existing Dialog wrapper, which supplies the portal, modal
focus management, Escape handling, and focus restoration. Command itself is
inline and does not open or close a modal or register a global hotkey.

```svelte
<script lang="ts">
  import * as Command from './lib/components/ui/command';
  import * as Dialog from './lib/components/ui/overlays/dialog';
  let open = $state(false);
  let input: HTMLInputElement | null = $state(null);
  let choice = $state('');
</script>

<Dialog.Root bind:open>
  <Dialog.Trigger>Find a setting</Dialog.Trigger>
  <Dialog.Content onOpenAutoFocus={(event) => {
    if (input) { event.preventDefault(); input.focus(); }
  }}>
    <Dialog.Title>Find a setting</Dialog.Title>
    <Dialog.Description>Type to filter, then press Enter to choose.</Dialog.Description>
    <Command.Root label="Search settings" loop>
      <Command.Input bind:ref={input} placeholder="Search settings…" />
      <Command.List aria-label="Settings">
        <Command.Empty>No matching settings.</Command.Empty>
        <Command.Viewport>
          <Command.Item value="theme" onSelect={() => {
            choice = 'Theme'; open = false;
          }}>Theme</Command.Item>
        </Command.Viewport>
      </Command.List>
    </Command.Root>
    <Dialog.Close>Close</Dialog.Close>
  </Dialog.Content>
</Dialog.Root>
<p aria-live="polite">{choice ? `Selected ${choice}` : ''}</p>
```

Do not add another `Dialog.Portal` around this `Content` wrapper. Close the
dialog explicitly after successful selection; keep it open if an action fails
and display an error outside the listbox. Use the consuming feature's action
instead of the sample `choice` assignment. Inline Command should not autofocus
on mount unless the surrounding interaction explicitly calls for it.

Manual check: search with and without matches; navigate and activate by
keyboard; confirm disabled items cannot activate; open the dialog, press
Escape, and confirm focus returns to its trigger. Check both themes and a
narrow window. No builds, tests, typechecks, or GUI checks were run.
