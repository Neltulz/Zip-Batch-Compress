# Additional controls

From a file directly in `src`, import from `./lib/components/ui/controls`. Components use Bits UI, existing theme tokens, 1rem text, visible keyboard focus, and at least 2rem pointer targets. Native attributes and Bits callbacks pass through unless owned by a wrapper. DOM `child` overrides are omitted to preserve the styled composition.

```svelte
<script lang="ts">
  import {
    Slider, RangeSlider, Combobox, Toggle,
    ToggleGroup, ToggleGroupMultiple, ToggleGroupItem,
  } from "./lib/components/ui/controls";
  import { Label } from "./lib/components/ui/forms";

  let level = $state(50);
  let range = $state([20, 80]);
  let format = $state("zip");
  let pinned = $state(false);
  let alignment = $state("left");
  let styles = $state<string[]>([]);
</script>

<span id="level-label">Level</span>
<Slider bind:value={level} min={0} max={100} step={1} aria-labelledby="level-label" />

<RangeSlider
  bind:value={range}
  min={0}
  max={100}
  getThumbProps={(index) => ({ "aria-label": index === 0 ? "Minimum level" : "Maximum level" })}
/>

<Label for="format">Format</Label>
<Combobox
  id="format"
  bind:value={format}
  options={[
    { value: "zip", label: "ZIP" },
    { value: "7z", label: "7-Zip" },
  ]}
/>

<Toggle bind:pressed={pinned}>Pin item</Toggle>

<ToggleGroup bind:value={alignment} aria-label="Alignment">
  <ToggleGroupItem value="left">Left</ToggleGroupItem>
  <ToggleGroupItem value="center">Center</ToggleGroupItem>
</ToggleGroup>

<ToggleGroupMultiple bind:value={styles} aria-label="Text style">
  <ToggleGroupItem value="bold">Bold</ToggleGroupItem>
  <ToggleGroupItem value="italic">Italic</ToggleGroupItem>
</ToggleGroupMultiple>
```

- `Slider` binds a number. `RangeSlider` binds a number array, rendering one thumb per entry. Their separate APIs preserve typed change and commit callbacks. Both support Bits bounds, numeric/discrete `step`, `orientation`, `dir`, `disabled`, `onValueChange`, and `onValueCommit`. Provide values within the declared bounds; RangeSlider defaults to `[0, 100]`. Slider forwards `aria-label`, `aria-labelledby`, and `aria-describedby` to its thumb. Use `thumbProps` for thumb-specific attributes or `aria-valuetext`; RangeSlider uses `getThumbProps(index, value)` for distinct thumb names/descriptions. Vertical sliders default to 12rem tall and accept custom class/style. Bits handles arrows, Home/End, and pointer interaction. For form submission, supply a hidden input bound to the value; Bits Slider does not create one.
- `Combobox` binds a selected string `value` and boolean `open`. Options are readonly `ComboboxOption[]` with unique `value`, `label`, and optional `disabled`. It filters labels using a case-insensitive substring by default; override `filter(option, query)` if needed. It selects existing options; closing discards unmatched free text and restores the selected label. Label it with `id` plus `Label`, `label` for an accessible name, or `inputProps` containing `aria-labelledby`/`aria-describedby`. Use `name`/`required` for form integration. `inputProps`, `triggerProps`, and `contentProps` customize their respective elements; `item(option, { selected, highlighted })` is a typed snippet for custom content. Arrow keys navigate, Enter selects, and Escape/Tab close through Bits. Filtering is local and is intended for modest option lists; remote fetching and free-text creation are outside this wrapper.
- `Toggle` binds boolean `pressed`. `ToggleGroup` binds one string; `ToggleGroupMultiple` binds a string array. Use `ToggleGroupItem` in either group with unique values. A single group permits an empty selection. Groups preserve Bits roving arrow-key focus, `orientation`, `loop`, and `disabled`; set `rovingFocus={false}` for individual Tab stops. Toggles default to `type="button"`. Give each control visible text or `aria-label` and name each group using `aria-label`/`aria-labelledby`. Toggle/ToggleGroupItem children may use a named `children({ pressed })` snippet. Toggles do not submit values automatically; use bound hidden inputs when needed.

For `SettingRow`, use its named `control({ labelId, descriptionId })` snippet. Pass those IDs as `aria-labelledby`/`aria-describedby` directly to Slider, Toggle, or a ToggleGroup; pass them through `inputProps` for Combobox. RangeSlider needs distinct names on its thumbs through `getThumbProps`.

No application, build, test, typecheck, lint, or GUI commands were run. Manually verify keyboard selection, long filtered lists, slider endpoints/commit callbacks, disabled controls, and both themes before relying on these controls in a feature.
