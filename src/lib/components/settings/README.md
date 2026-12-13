# Settings layout

Import `SettingGroup`, `SettingRow`, and `SettingExpander` from
`./lib/components/settings` (relative to `src`). Rows can contain a control,
navigate to another page, or expand to show additional options. Groups connect
adjacent rows with separators. Styling follows the application's theme.

```svelte
<script lang="ts">
  import { SettingGroup, SettingRow, SettingExpander } from './lib/components/settings';
  import { Switch } from './lib/components/ui/forms';

  let enabled = $state(false);
  let detailsOpen = $state(false);
</script>

<SettingGroup title="General">
  <SettingRow label="Enable feature" description="Allow this feature to run.">
    {#snippet control({ labelId, descriptionId })}
      <Switch bind:checked={enabled} aria-labelledby={labelId} aria-describedby={descriptionId} />
    {/snippet}
  </SettingRow>
  <SettingRow variant="navigation" label="More settings" onNavigate={() => { /* Navigate. */ }} />
  <SettingExpander label="Advanced" bind:open={detailsOpen}>
    Additional settings go here.
  </SettingExpander>
</SettingGroup>
```

Apply the supplied `labelId` and `descriptionId` to each control so assistive
technology can identify it. For `Select`, pass these attributes in its
`triggerProps`. An expander's optional `control` snippet sits beside its
expansion button and manages its own disabled state. Navigation rows accept
either `href` or `onNavigate`; they do not contain separate controls.
