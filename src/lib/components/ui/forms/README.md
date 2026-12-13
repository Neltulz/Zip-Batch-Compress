# Form controls

Import controls from `./lib/components/ui/forms` relative to `src`, or import an individual `.svelte` file. Each component loads the shared, theme-token-based CSS itself. The application uses a 12px root; control text is 1rem and interactive targets are at least 2rem (24px).

These Svelte 5 wrappers use Bits UI primitives. Native attributes, ARIA attributes, event handlers, and Bits change callbacks pass through to the corresponding control. Each control exposes a bindable `ref`. The wrappers own their visual markup; Bits `child` overrides are intentionally omitted.

```svelte
<script lang="ts">
  import {
    Button, Input, Label, Checkbox, RadioGroup, RadioGroupItem,
    Switch, Select, Textarea,
  } from "./lib/components/ui/forms";

  let title = $state("");
  let notes = $state("");
  let enabled = $state(false);
  let checked = $state(false);
  let mode = $state("balanced");
  let destination = $state("");
</script>

<Label for="title">Title</Label>
<Input id="title" bind:value={title} aria-describedby="title-hint" />
<p id="title-hint">Choose a short display name.</p>

<Label for="notes">Notes</Label>
<Textarea id="notes" bind:value={notes} rows={4} />

<div>
  <Checkbox id="confirm" bind:checked />
  <Label for="confirm">Include this item</Label>
</div>

<div>
  <Switch id="enabled" bind:checked={enabled} />
  <Label for="enabled">Enable this option</Label>
</div>

<p id="mode-label">Mode</p>
<RadioGroup bind:value={mode} aria-labelledby="mode-label">
  <div>
    <RadioGroupItem id="balanced" value="balanced" />
    <Label for="balanced">Balanced</Label>
  </div>
  <div>
    <RadioGroupItem id="fast" value="fast" />
    <Label for="fast">Fast</Label>
  </div>
</RadioGroup>

<Label for="destination">Destination</Label>
<Select
  id="destination"
  bind:value={destination}
  options={[
    { value: "local", label: "Local folder" },
    { value: "custom", label: "Choose a folder" },
  ]}
  placeholder="Choose a destination"
/>

<Button variant="primary" onclick={() => { /* Handle the action. */ }}>Apply</Button>
```

- Give every Input, Textarea, Checkbox, RadioGroupItem, and Switch a visible `Label` linked by matching `for`/`id`, or an accessible name using `aria-label`/`aria-labelledby`. Name RadioGroup with `aria-labelledby` or `aria-label`. Describe hints/errors with `aria-describedby`; `aria-invalid="true"` gives controls an error border.
- Button renders a button and defaults to `type="button"`; specify `type="submit"` for form submission. Variants are `default`, `primary`, `ghost`, and `danger`; sizes are `default`, `small`, and `icon`. Give icon-only buttons an `aria-label`.
- Input and Textarea bind string `value` and forward `onValueChange`. Input is a text-entry primitive; use Checkbox, RadioGroupItem, and Switch for selection controls.
- Checkbox supports `bind:checked` and `bind:indeterminate`. Switch supports `bind:checked`. Bits handles Space activation and the associated form inputs. Provide `name` when these values should participate in form submission.
- RadioGroup supports `bind:value`, `orientation`, `disabled`, `required`, and Bits keyboard navigation. Each RadioGroupItem needs a unique `value` within its group.
- Select is single-selection and supports `bind:value`, `bind:open`, `name`, `disabled`, `required`, `onValueChange`, and `onOpenChange`. Its `options` are readonly `SelectOption[]` with unique string `value`, string `label`, and optional `disabled`. It supplies labels to Bits for keyboard typeahead. Label its trigger using `id` plus `Label`, the `label` prop for an accessible name, or `triggerProps={{ "aria-labelledby": "...", "aria-describedby": "..." }}`. `triggerProps` and `contentProps` customize their respective Bits elements; `item` is an optional snippet receiving `(option, { selected, highlighted })`. The popup is portaled and scrolls natively.

Keyboard behavior, form integration, and rendering still need the user's manual checks. No application, build, test, lint, or typecheck commands were run for these components.

## Setting rows

`SettingRow` supplies label and description IDs to its named `control` snippet. Use those IDs on the control so the visible row text supplies its accessible name and description. From a file directly in `src`, import `SettingRow` from `./lib/components/settings`; from inside this forms directory, the same barrel is `../../settings`.

```svelte
<script lang="ts">
  import { SettingRow } from "./lib/components/settings";
  import { Switch, Select } from "./lib/components/ui/forms";

  let enabled = $state(false);
  let mode = $state("balanced");
</script>

<SettingRow label="Enable option" description="Use this option for this session.">
  {#snippet control({ labelId, descriptionId })}
    <Switch bind:checked={enabled} aria-labelledby={labelId} aria-describedby={descriptionId} />
  {/snippet}
</SettingRow>

<SettingRow label="Mode" description="Choose the preferred mode.">
  {#snippet control({ labelId, descriptionId })}
    <Select
      bind:value={mode}
      options={[
        { value: "balanced", label: "Balanced" },
        { value: "fast", label: "Fast" },
      ]}
      triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }}
    />
  {/snippet}
</SettingRow>
```
