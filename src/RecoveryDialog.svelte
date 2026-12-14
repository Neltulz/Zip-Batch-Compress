<script lang="ts">
  import { untrack } from "svelte";
  import { Button, Input } from "./lib/components/ui/forms";
  import { Dialog } from "./lib/components/ui/overlays";
  import { getRecoveryRecords, openRecovery, restoreRecovery, type RecoveryRecord } from "./lib/recovery-native";

  let { disabled = false, refreshKey = "", onopenchange }: { disabled?: boolean; refreshKey?: string; onopenchange?: (open: boolean) => void } = $props();
  let open = $state(false);
  let records = $state<RecoveryRecord[]>([]);
  let busy = $state(false);
  let error = $state("");
  let notice = $state("");
  let search = $state("");
  let limit = $state(100);
  let selectedId = $state<string | null>(null);
  let needsRefresh = $state<string[]>([]);
  const filtered = $derived(records.filter((record) => `${record.originalPath} ${record.state} ${record.message}`.toLowerCase().includes(search.toLowerCase())));
  const selected = $derived(records.find((record) => record.id === selectedId));
  const attentionCount = $derived(records.filter((record) => ["staged", "attention", "uncertain", "journal-error"].includes(record.state)).length);
  function message(error: unknown) { return typeof error === "string" ? error : error instanceof Error ? error.message : "The recovery operation failed."; }
  function setOpen(next: boolean) { if (!busy) { open = next; onopenchange?.(next); } }
  async function refresh() {
    if (busy || disabled) return;
    busy = true;
    try { records = await getRecoveryRecords(); needsRefresh = []; error = ""; }
    catch (cause) { error = `Could not read recovery records: ${message(cause)}`; }
    finally { busy = false; }
  }
  function replace(record: RecoveryRecord) { records = records.map((entry) => entry.id === record.id ? record : entry); }
  async function inspect(id: string) {
    if (busy || disabled) return;
    busy = true; notice = "";
    try { replace(await openRecovery(id)); needsRefresh = needsRefresh.filter((entry) => entry !== id); selectedId = id; error = ""; }
    catch (cause) { error = `Could not open recovery record: ${message(cause)}`; }
    finally { busy = false; }
  }
  async function restore(id: string) {
    if (busy || disabled || needsRefresh.includes(id)) return;
    busy = true; notice = ""; selectedId = id;
    try { const record = await restoreRecovery(id); replace(record); selectedId = id; error = ""; notice = record.message; }
    catch (cause) { needsRefresh = [...needsRefresh, id]; error = `Could not confirm restoration: ${message(cause)} Refresh the record before taking another action.`; }
    finally { busy = false; }
  }
  $effect(() => { refreshKey; if (!disabled) untrack(() => { void refresh(); }); });
</script>

<Button disabled={disabled || busy} onclick={() => { setOpen(true); void refresh(); }}>{busy && !open ? "Checking recovery…" : `Open Recovery...${records.length ? ` (${records.length})` : ""}`}</Button>
{#if attentionCount > 0 && !open}<p class="recovery-error" role="status">{attentionCount} recovery records need review. Open Recovery before taking further action on these files.</p>{/if}
{#if error && !open}<p class="recovery-error" role="alert">{error}</p>{/if}
<Dialog.Root {open} onOpenChange={setOpen}>
  <Dialog.Content class="recovery-dialog">
    <Dialog.Title>Original-file recovery</Dialog.Title>
    <Dialog.Description>Durable records track each captured file through staging and the Recycle Bin. Interrupted or uncertain operations are never replayed automatically.</Dialog.Description>
    <p>Windows Recycle Bin Restore returns a recycled file to its staging path. Restore it there first, select Refresh here, then use Restore to original. This app restores only a validated staged file and never overwrites an existing destination.</p>
    {#if error}<p class="recovery-error" role="alert">{error}</p>{/if}
    {#if notice}<p role="status">{notice}</p>{/if}
    {#if busy}<p role="status">Checking recovery…</p>{/if}
    <Input aria-label="Filter recovery records" placeholder="Filter original paths or outcomes" bind:value={search} oninput={() => { limit = 100; }} />
    <div class="recovery-records">
      {#if !records.length && !busy}<p>No durable recovery records were found.</p>{/if}
      {#each filtered.slice(0, limit) as record (record.id)}
        <article>
          <strong>{record.originalPath}</strong>
          <p>{record.state}: {record.message}</p>
          <div class="record-actions"><Button disabled={busy || disabled} onclick={() => void inspect(record.id)}>Open Recovery</Button><Button disabled={busy || disabled || !record.canRestore || needsRefresh.includes(record.id)} onclick={() => void restore(record.id)}>Restore to original</Button></div>
          {#if needsRefresh.includes(record.id)}<p role="status">Refresh this record before attempting restoration again.</p>{/if}
        </article>
      {/each}
    </div>
    {#if filtered.length > limit}<Button disabled={busy} onclick={() => { limit += 100; }}>Show 100 more</Button>{/if}
    {#if selected}
      <dl><dt>Original</dt><dd>{selected.originalPath}</dd><dt>Staging</dt><dd>{selected.stagingPath}</dd><dt>Recovery directory</dt><dd>{selected.recoveryDirectory}</dd><dt>Verified archive</dt><dd>{selected.archivePath}</dd>{#if selected.recycledPath}<dt>Recycle Bin item</dt><dd>{selected.recycledPath}</dd>{/if}</dl>
    {/if}
    <p>Retained, failed, or uncertain outcomes need review. Keep recovery directories and journals until recovery is resolved. Restoring inside a cloud folder can sync the restored file to other devices.</p>
    <div class="ui-dialog-actions"><Button disabled={busy || disabled} onclick={() => void refresh()}>Refresh</Button><Dialog.Close disabled={busy}>Close</Dialog.Close></div>
  </Dialog.Content>
</Dialog.Root>

<style>
  :global(.recovery-dialog) { width: min(60rem, calc(100vw - 2rem)); max-width: 60rem; }
  .recovery-records { max-height: 35vh; overflow: auto; }
  article { padding: .75rem 0; border-bottom: 1px solid var(--border); }
  article p { margin-block: .4rem; }
  strong, dd { overflow-wrap: anywhere; }
  .record-actions { display: flex; flex-wrap: wrap; gap: .5rem; }
  .recovery-error { color: var(--error); }
  dl { max-height: 10rem; overflow: auto; }
  dt { font-weight: 600; }
  dd { margin: .2rem 0 .7rem; }
</style>
