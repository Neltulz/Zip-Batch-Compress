<script lang="ts">
  import { onMount, tick } from "svelte";
  import TitleBar from "./TitleBar.svelte";
  import CompressorView from "./CompressorView.svelte";
  import { loadTheme, saveTheme, type ThemePreference } from "./theme";
  import SharedInfoTooltip from "./lib/components/ui/SharedInfoTooltip.svelte";
  import { AlertDialog } from "./lib/components/ui/overlays";
  import { Button, Select } from "./lib/components/ui/forms";
  import { appendUsableSessionRecovery, applySessionSafely, captureSessionSnapshot, createEmptySessionSnapshot, hasSessionItems, listUsableSessionRecoveries, loadCurrentSession, preserveRawSessionBackup, SessionRecoveryError, type SessionSnapshot } from "./lib/session-recovery";

  let theme = $state<ThemePreference>("system");
  let error = $state("");
  let compressor: ReturnType<typeof CompressorView> | undefined = $state();
  let workspaceReady = $state(false);
  let sessionOpen = $state(false);
  let sessionMode = $state<"startup" | "manual">("startup");
  let sessionBusy = $state(false);
  let sessionError = $state("");
  let sessionUiReady = $state(false);
  let sessionChoices = $state<SessionSnapshot[]>([]);
  let selectedSession = $state("0");
  const sessionMarker = "workspace-session:hmr:v1";
  const restoreDialogKey = "restore-dialog:hmr:v1";
  const sessionOptions = $derived(sessionChoices.map((snapshot, index) => {
    const files = JSON.parse(snapshot.values["drop-paths:v1"] ?? "[]") as unknown[];
    const queued = JSON.parse(snapshot.values["compression-queue:v1"] ?? "[]") as unknown[];
    return { value: String(index), label: `${new Date(snapshot.capturedAt).toLocaleString()} · ${files.length} files · ${queued.length} queued` };
  }));
  function updateTheme(next: ThemePreference) {
    theme = next;
    document.documentElement.dataset.theme = next;
    try { saveTheme(localStorage, next); error = ""; }
    catch { error = "Could not save the theme preference."; }
  }
  function clearLastDrop() {
    compressor?.clearInputs();
  }
  function uniqueSessions(sessions: readonly SessionSnapshot[]): SessionSnapshot[] {
    const seen = new Set<string>();
    return sessions.filter((snapshot) => {
      if (!hasSessionItems(snapshot)) return false;
      const fingerprint = JSON.stringify(snapshot.values);
      if (seen.has(fingerprint)) return false;
      seen.add(fingerprint); return true;
    });
  }
  function openPreviousSession() {
    try {
      const available = listUsableSessionRecoveries(localStorage);
      sessionChoices = [...available.snapshots];
      selectedSession = "0";
      sessionMode = "manual";
      sessionError = available.warning ? "Some saved sessions could not be read and were kept unchanged." : "";
      sessionOpen = true;
    } catch (caught) { error = caught instanceof Error ? caught.message : "Could not read saved sessions."; }
  }
  async function applySession(restore: boolean) {
    if (sessionBusy) return;
    const selected = sessionChoices[Number(selectedSession)];
    if (restore && !selected) { sessionError = "Choose a session to restore."; return; }
    sessionBusy = true; sessionError = "";
    const wasReady = workspaceReady;
    try {
      if (wasReady) { await tick(); workspaceReady = false; await tick(); }
      let current: SessionSnapshot | null = null;
      let journal: SessionSnapshot | null = null;
      let unreadable = false;
      try { current = captureSessionSnapshot(localStorage); } catch { unreadable = true; }
      try { journal = loadCurrentSession(localStorage); } catch { unreadable = true; }
      if (unreadable) preserveRawSessionBackup(localStorage);
      let recoveryWarning = false;
      if (current && hasSessionItems(current)) recoveryWarning = appendUsableSessionRecovery(localStorage, current) || recoveryWarning;
      if (journal && hasSessionItems(journal)) recoveryWarning = appendUsableSessionRecovery(localStorage, journal) || recoveryWarning;
      sessionStorage.removeItem("open-dialog:hmr:v1");
      const target = restore && selected ? selected : createEmptySessionSnapshot();
      const oldMarker = sessionStorage.getItem(sessionMarker);
      sessionStorage.setItem(sessionMarker, "active");
      try { applySessionSafely(localStorage, target); }
      catch (caught) {
        try { if (oldMarker === null) sessionStorage.removeItem(sessionMarker); else sessionStorage.setItem(sessionMarker, oldMarker); }
        catch { /* Workspace rollback is handled separately. */ }
        throw caught;
      }
      sessionOpen = false;
      workspaceReady = true;
      if (recoveryWarning) error = "A saved session collection could not be read; its data was retained and the current session was backed up separately.";
    } catch (caught) {
      sessionError = caught instanceof Error ? caught.message : "Could not restore the session.";
      if (wasReady && !(caught instanceof SessionRecoveryError && caught.rollbackFailed)) workspaceReady = true;
    } finally { sessionBusy = false; }
  }
  onMount(() => {
    try { theme = loadTheme(localStorage); }
    catch { error = "Could not restore the saved theme; using system default."; }
    document.documentElement.dataset.theme = theme;
    try {
      const active = sessionStorage.getItem(sessionMarker) === "active";
      if (active) {
        workspaceReady = true;
        const savedDialog = sessionStorage.getItem(restoreDialogKey);
        if (savedDialog !== null) {
          const parsed: unknown = JSON.parse(savedDialog);
          if (typeof parsed !== "string" || !/^\d+$/.test(parsed)) throw new Error("Invalid restore dialog state.");
          openPreviousSession();
          if (Number(parsed) < sessionChoices.length) selectedSession = parsed;
        }
      } else {
        const candidates: SessionSnapshot[] = [];
        const problems: string[] = [];
        try { candidates.push(captureSessionSnapshot(localStorage)); } catch { problems.push("current workspace"); }
        try { const journal = loadCurrentSession(localStorage); if (journal) candidates.push(journal); } catch { problems.push("session journal"); }
        try { const available = listUsableSessionRecoveries(localStorage); candidates.push(...available.snapshots); if (available.warning) problems.push("some saved sessions"); } catch { problems.push("saved sessions"); }
        sessionChoices = uniqueSessions(candidates);
        if (problems.length) error = `Could not read ${problems.join(", ")}; the original data was retained.`;
        if (sessionChoices.length) { sessionMode = "startup"; sessionOpen = true; }
        else {
          if (problems.includes("current workspace") || problems.includes("session journal")) {
            try { preserveRawSessionBackup(localStorage); }
            catch (caught) {
              error = caught instanceof Error ? caught.message : "Could not preserve the unreadable session data.";
              return;
            }
          }
          sessionStorage.setItem(sessionMarker, "active"); workspaceReady = true;
        }
      }
      sessionUiReady = true;
    } catch (caught) {
      error = caught instanceof Error ? caught.message : "Could not inspect saved sessions.";
      workspaceReady = true;
    }
  });
  $effect(() => {
    if (!sessionUiReady) return;
    try {
      if (sessionOpen && sessionMode === "manual") sessionStorage.setItem(restoreDialogKey, JSON.stringify(selectedSession));
      else sessionStorage.removeItem(restoreDialogKey);
    } catch { error = "Could not save the restore dialog for hot reload."; }
  });
</script>

<TitleBar onClear={clearLastDrop} onRestore={openPreviousSession} {theme} onThemeChange={updateTheme} />
{#if error}<p class="error" role="alert">{error}</p>{/if}
<main>{#if workspaceReady}<CompressorView bind:this={compressor} />{/if}</main>
<SharedInfoTooltip />

<AlertDialog.Root open={sessionOpen} onOpenChange={(open) => { if (!open && sessionMode === "manual" && !sessionBusy) sessionOpen = false; }}>
  <AlertDialog.Content>
    <AlertDialog.Title>{sessionMode === "startup" ? "Resume a previous session?" : "Restore a previous session?"}</AlertDialog.Title>
    <AlertDialog.Description>{sessionChoices.length ? (sessionMode === "startup" ? "Choose a saved session to continue, or start fresh. Saved sessions remain available from the File menu." : "Restoring replaces the current file list and queue. Your current session will be saved for later.") : "There are no previous sessions to restore yet."}</AlertDialog.Description>
    {#if sessionChoices.length > 1}<Select options={sessionOptions} bind:value={selectedSession} label="Saved session" />{/if}
    {#if sessionError}<p class="session-error" role="alert">{sessionError}</p>{/if}
    <div class="ui-dialog-actions">
      {#if sessionMode === "startup"}<Button disabled={sessionBusy} onclick={() => void applySession(false)}>Start fresh</Button>{:else}<AlertDialog.Cancel disabled={sessionBusy}>Cancel</AlertDialog.Cancel>{/if}
      {#if sessionChoices.length}<Button variant="primary" disabled={sessionBusy} onclick={() => void applySession(true)}>Restore session</Button>{/if}
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<style>
  :global(html), :global(body), :global(#app) { height: 100%; }
  :global(body) { margin: 0; overflow: hidden; font-family: system-ui, sans-serif; color: var(--text); background: var(--workspace-bg); }
  :global(#app) { display: flex; flex-direction: column; min-height: 0; }
  main { flex: 1; min-height: 0; min-width: 0; }
  .error { margin: 0; padding: 0.667rem 1rem; color: var(--error); }
  .session-error { color: var(--error); }
</style>
