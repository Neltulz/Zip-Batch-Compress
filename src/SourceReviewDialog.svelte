<script lang="ts">
  import { Button, Input } from "./lib/components/ui/forms";
  import { Dialog } from "./lib/components/ui/overlays";
  import { ScrollArea } from "./lib/components/ui/scroll-area";
  import type { SourceReview } from "./lib/source-review";

  let {
    open = $bindable(false),
    review,
    busy,
    error,
    onrefresh,
  }: {
    open?: boolean;
    review: SourceReview | null;
    busy: boolean;
    error: string;
    onrefresh: () => void;
  } = $props();
  let search = $state("");
  let limit = $state(200);
  const labels = { added: "Added", missing: "Missing", changed: "Changed", uncertain: "Could not verify" };
  const changes = $derived((review?.items ?? []).flatMap((item) => item.changes.map((change) => ({ ...change, itemPath: item.path }))));
  const filtered = $derived(changes.filter((change) => `${change.path} ${change.detail} ${change.itemPath}`.toLowerCase().includes(search.toLowerCase())));
  const shown = $derived(filtered.slice(0, limit));
</script>

<Dialog.Root {open} onOpenChange={(next) => { if (!busy) open = next; }}>
  <Dialog.Content class="source-review-dialog">
    <Dialog.Title>Review retained originals</Dialog.Title>
    <Dialog.Description>Compare retained sources with this run's verified manifest. This read-only comparison covers only retained items that were archived successfully.</Dialog.Description>
    {#if busy}
      <p role="status">Inspecting source files and computing SHA-256. Large files can take a while.</p>
    {:else if error}
      <p class="review-error" role="alert">{error}</p>
    {:else if review}
      <p>Comparison finished {new Date(review.inspectedAt).toLocaleString()} for {review.items.length} retained queue items. {review.items.reduce((total, item) => total + item.unchangedFiles, 0)} files matched their verified content and metadata when read.</p>
      {#if review.items.some((item) => !item.complete)}<p class="review-error">Some paths or streams could not be inspected fully. Keep these originals and resolve the reported issue before creating a fresh archive.</p>{/if}
      {#if changes.length}
        <p>{changes.length} findings. Added files are outside the earlier archive. Changed files need a fresh archive before cleanup. Missing paths require manual review.</p>
        <Input aria-label="Filter source findings" placeholder="Filter paths or details" bind:value={search} oninput={() => { limit = 200; }} />
        <div class="review-findings">
          <ScrollArea label="Source findings" viewportProps={{ tabindex: 0 }}>
          <table>
            <thead><tr><th>Finding</th><th>Path and details</th></tr></thead>
            <tbody>{#each shown as change, index (`${change.kind}:${change.path}:${index}`)}
              <tr><td>{labels[change.kind]}</td><td><strong>{change.path}</strong><span>{change.detail}</span></td></tr>
            {/each}</tbody>
          </table>
          </ScrollArea>
        </div>
        <p>Showing {shown.length} of {filtered.length} matching findings.</p>
        {#if shown.length < filtered.length}<Button onclick={() => { limit += 200; }}>Show 200 more</Button>{/if}
      {:else}
        <p>No differences were detected in the inspected source entries.</p>
      {/if}
      <details><summary>Reference archives — not rechecked by this comparison</summary><ul>{#each review.items as item (item.id)}<li><strong>{item.path}</strong><span>{item.archivePath}</span></li>{/each}</ul></details>
    {/if}
    <p>Files and streams can change after they are read. This report does not authorize cleanup or deletion. Verify the current archive again before any manual cleanup. Permanent deletion remains unavailable because protection against new unarchived streams has not been established for supported local, cloud, and network paths.</p>
    <div class="ui-dialog-actions">
      <Button disabled={busy} onclick={() => { search = ""; limit = 200; onrefresh(); }}>Refresh comparison</Button>
      <Dialog.Close disabled={busy}>Close — keep originals</Dialog.Close>
    </div>
  </Dialog.Content>
</Dialog.Root>

<style>
  :global(.source-review-dialog) { width: min(64rem, calc(100vw - 2rem)); max-width: 64rem; }
  .review-findings { height: min(24rem, 35vh); min-height: 8rem; border: 1px solid var(--border); margin-top: 1rem; }
  table { width: 100%; border-collapse: collapse; text-align: left; }
  th, td { padding: .6rem; border-bottom: 1px solid var(--border); vertical-align: top; }
  th { position: sticky; top: 0; background: var(--surface); }
  td:first-child { width: 9rem; white-space: nowrap; }
  strong, span { display: block; overflow-wrap: anywhere; }
  .review-error { color: var(--error); }
  ul { max-height: 8rem; overflow: auto; padding-left: 1.5rem; }
</style>
