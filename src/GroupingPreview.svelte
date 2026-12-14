<script lang="ts">
  import { Switch, Button } from "./lib/components/ui/forms";
  import { SettingGroup, SettingRow } from "./lib/components/settings";
  import { ScrollArea } from "./lib/components/ui/scroll-area";

  let { enabled = $bindable(true) }: { enabled?: boolean } = $props();
</script>

<SettingGroup title="Related files" onReset={() => { enabled = true; }} isDefault={enabled}>
  <SettingRow label="Include related files" info="Combine a primary file and matching companion files from the same folder into one archive. Related files are scanned when the batch starts. A separately queued primary is never consumed as a companion." onReset={() => { enabled = true; }} isDefault={enabled}>
    {#snippet control({ labelId, descriptionId })}
      <Switch bind:checked={enabled} aria-labelledby={labelId} aria-describedby={descriptionId} />
    {/snippet}
  </SettingRow>
</SettingGroup>

<div class="grouping">
    <h3>Companion rules</h3>
    <ScrollArea class="rules-scroll" orientation="horizontal" label="Example companion file rules">
      <table>
        <thead><tr><th scope="col">Primary file</th><th scope="col">Companion patterns</th></tr></thead>
        <tbody>
          <tr><th scope="row">.ut3</th><td>.ini, .upk, _Content.upk, _Content_*.upk, _LOC_*.upk, .txt, _Readme.txt, _Readme_*.txt, -Readme.txt, and [space]Readme.txt</td></tr>
          <tr><th scope="row">.upk</th><td>.ini</td></tr>
          <tr><th scope="row">.umap</th><td>None — archived individually</td></tr>
        </tbody>
      </table>
    </ScrollArea>
    <Button disabled>Manage rules...</Button>
</div>

<style>
  .grouping { display: flex; flex-direction: column; align-items: flex-start; gap: 0.833rem; }
  h3 { margin: 0; color: var(--text); font-size: 1.167rem; font-weight: 600; }
  .grouping :global(.rules-scroll) { height: auto; }
  .grouping :global(.rules-scroll [data-scroll-area-viewport]) { height: auto; }
  table { width: 100%; min-width: 38rem; border-collapse: collapse; text-align: left; background: var(--surface); }
  th, td { padding: 0.667rem 0.833rem; border: 1px solid var(--border); vertical-align: top; }
  thead th { background: var(--panel); }
  tbody th { white-space: nowrap; }
</style>
