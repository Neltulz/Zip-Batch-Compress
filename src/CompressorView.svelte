<script lang="ts">
  import { onMount, tick, type ComponentProps } from "svelte";
  import { DragDropProvider, PointerSensor, KeyboardSensor } from "@dnd-kit/svelte";
  import FileDragHandle, { FILE_DRAG_TYPE } from "./FileDragHandle.svelte";
  import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import CheckCheck from "@lucide/svelte/icons/check-check";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import FolderDown from "@lucide/svelte/icons/folder-down";
  import ListMinus from "@lucide/svelte/icons/list-minus";
  import ListPlus from "@lucide/svelte/icons/list-plus";
  import ListX from "@lucide/svelte/icons/list-x";
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { invoke } from "@tauri-apps/api/core";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Button, Checkbox, Input, RadioGroup, RadioGroupItem, Select, Switch } from "./lib/components/ui/forms";
  import { AlertDialog, Progress } from "./lib/components/ui/overlays";
  import { ScrollArea } from "./lib/components/ui/scroll-area";
  import { SettingGroup, SettingRow } from "./lib/components/settings";
  import GroupingPreview from "./GroupingPreview.svelte";
  import InfoTooltip from "./lib/components/ui/InfoTooltip.svelte";
  import QueueStatusBar from "./QueueStatusBar.svelte";
  import DuplicateNotice from "./DuplicateNotice.svelte";
  import SourceReviewDialog from "./SourceReviewDialog.svelte";
  import RecoveryDialog from "./RecoveryDialog.svelte";
  import CleanupOutcomes from "./CleanupOutcomes.svelte";
  import type { DuplicateItem } from "./lib/duplicate-item";
  import { panelResize } from "./lib/panel-resize";
  import { Tabs, Toolbar } from "./lib/components/ui/navigation";
  import { DEFAULT_PANEL_WIDTH, MIN_PANEL_WIDTH, MAX_PANEL_WIDTH, loadPanelWidths, savePanelWidths } from "./lib/panel-width-storage";
  import { loadPaths, savePaths } from "./path-storage";
  import { loadQueue, saveQueue, uniqueQueueByPath, validSubfolderName, validAbsoluteFolder, type ArchiveDestination, type QueueItem } from "./queue-storage";
  import { resolveGroupDropTarget, destinationOf, type DropDestination, type GroupDropTarget } from "./lib/group-drop-target";
  import { formatPath } from "./lib/format-path";
  import { loadSelections, saveSelections } from "./lib/selection-storage";
  import { loadGroups, saveGroups, type ItemGroup } from "./lib/group-storage";
  import { loadCollapsedGroups, saveCollapsedGroups } from "./lib/group-expansion-storage";
  import { loadDialogSession, saveDialogSession, type DialogSession, type PendingDrop } from "./lib/dialog-session";
  import { applyRangeSelection } from "./lib/range-selection";
  import { captureSessionSnapshot, saveCurrentSession } from "./lib/session-recovery";
  import GroupHeader from "./lib/components/ui/GroupHeader.svelte";
  import { loadSettings, saveSettings, type SettingsSnapshot } from "./lib/settings-storage";
  import { archiveFormats, isArchiveFormat, methodsByFormat, resolvedMethod, dictionarySizes, wordSizes, ppmdMemorySizes, ppmdOrders, solidModes, threadCounts, defaultCompressionOptions, effectiveCompressionOptions, type ArchiveFormat } from "./lib/compression-options";
  import { cleanupOriginals, getQueueRun, observeQueueRun, reviewOriginals, startQueue, stopQueue } from "./lib/queue-native";
  import type { SourceReview } from "./lib/source-review";
  import { cleanupCounts, elapsedRun, newerRun, queueMatchesRun, queueRunStatus, runCounts, runIsBusy, runOutcomeNotice, type RunSnapshot } from "./lib/queue-run";

  let compression = $state("Normal");
  let archiveFormat = $state<ArchiveFormat>("7z");
  let compressionSettings = $state(defaultCompressionOptions());
  let isLzmaMethod = $derived((compressionSettings.method === "Automatic" && archiveFormat === "7z") || ["LZMA", "LZMA2"].includes(compressionSettings.method));
  let parallel = $state<number | undefined>(6);
  let originalAction = $state("Move to subfolder");
  let originalsSubfolder = $state("_ZIPBC_Originals");
  let archiveDestinationMode = $state("subfolder");
  let archiveSubfolder = $state("_ZIPBC_Archives");
  let customArchiveFolder = $state("");
  let conflictAction = $state("Rename new");
  let leftWidth = $state(DEFAULT_PANEL_WIDTH);
  let rightWidth = $state(DEFAULT_PANEL_WIDTH);
  let widthError = $state("");
  let operationError = $state("");
  let selectionError = $state("");
  let settingsError = $state("");
  let settingsStorageReady = $state(false);
  let selectionStorageReady = $state(false);
  let inputStorageReady = $state(true);
  let queueStorageReady = $state(true);
  let paths = $state<string[]>([]);
  let selectedPaths = $state<string[]>([]);
  let selectedPathSet = $derived(new Set(selectedPaths));
  let queue = $state<QueueItem[]>([]);
  let selectedQueueIds = $state<string[]>([]);
  let selectedQueueIdSet = $derived(new Set(selectedQueueIds));
  let fileSelectionAnchor: string | null = null;
  let queueSelectionAnchor: string | null = null;
  let queueSelectionMode = $state(false);
  let groups = $state<ItemGroup[]>([]);
  let collapsedGroups = $state<string[]>([]);
  let expansionStorageReady = $state(false);
  let expansionError = $state("");
  let groupStorageReady = $state(false);
  let groupError = $state("");
  let pendingGroupCleanup = $state<string[]>([]);
  let pendingGroupSeparation = $state(false);
  let clearQueueOpen = $state(false);
  let clearQueueError = $state("");
  let clearQueueButton = $state<HTMLElement | null>(null);
  let queueRemovalOpen = $state(false);
  let queueRemovalTargets = $state<string[]>([]);
  let queueRemovalError = $state("");
  let queueRemovalAllGroup = $state(false);
  let moveConfirmOpen = $state(false);
  let confirmMoves = $state(true);
  let folderDropPreference = $state<"ask" | "folder" | "contents" | "recursive">("ask");
  let folderChoiceOpen = $state(false);
  let folderChoiceDraft = $state<FolderChoice>("folder");
  let looseChoiceDraft = $state<LooseChoice>("separate");
  let showFolderChoices = $state(false);
  let showLooseChoices = $state(false);
  let showGroupConfirmation = $state(false);
  let destinationGroupName = $state("");
  let folderScanning = $state(false);
  let folderChoiceResolver: ((choice: DropChoice | null) => void) | null = null;
  let dropHandlerActive = false;
  let processingDrops = false;
  let incomingDrops = $state<PendingDrop[]>([]);
  let activeDrop = $state<{ paths: string[]; destination: DropDestination; choice: FolderChoice | null; looseChoice: LooseChoice | null } | null>(null);
  let dialogSessionReady = $state(false);
  let dialogSessionError = $state("");
  let foregroundError = $state("");
  let sessionJournalError = $state("");
  let duplicateDialogOpen = $state(false);
  let skipMovePrompt = $state(false);
  let moveDirection = $state<"queue" | "files">("queue");
  let moveTargets = $state<string[]>([]);
  let inputRemovalOpen = $state(false);
  let inputRemovalMode = $state<"selected" | "all" | "group">("selected");
  let inputRemovalTargets = $state<string[]>([]);
  let inputRemovalError = $state("");
  let run = $state<RunSnapshot | null>(null);
  let runReady = $state(false);
  let runCommandBusy = $state(false);
  let runError = $state("");
  let startConfirmOpen = $state(false);
  let startItems = $state<QueueItem[]>([]);
  let startParallel = $state(6);
  let cleanupConfirmOpen = $state(false);
  let cleanupAction = $state("");
  let sourceReviewOpen = $state(false);
  let sourceReviewBusy = $state(false);
  let sourceReviewError = $state("");
  let sourceReview = $state<SourceReview | null>(null);
  let recoveryOpen = $state(false);
  const recycleWarning = "Recycle verified files individually, including files inside folders and verified companion files. Changed, new, locked, or uncertain files are retained or reported for recovery; folder shells remain. Files are first captured to durable staging on the same volume. Windows Recycle Bin Restore returns them to staging; use Open Recovery and Restore to original afterward. A concurrent change after the last check can still cross the Shell handoff gap. Recycling in Dropbox or another cloud folder can sync removals to other devices. Recycling never falls back to permanent deletion.";
  let runNow = $state(Date.now());
  const processing = $derived(runIsBusy(run));
  const cleanupAllowed = $derived(run?.cleanupAvailable === true && queueMatchesRun(run, queue));
  const sourceReviewAllowed = $derived((run?.cleanupCount ?? 0) > 0 && !processing && queueMatchesRun(run, queue));
  const queueLocked = $derived(!runReady || processing || runCommandBusy || startConfirmOpen || sourceReviewOpen || recoveryOpen);
  const counts = $derived(runCounts(run));
  const cleanupFileCounts = $derived(cleanupCounts(run));
  const runResults = $derived(new Map(run?.items.map((item) => [item.id, item]) ?? []));
  const elapsed = $derived(elapsedRun(run, runNow));
  const status = $derived(queueRunStatus(run, queue.length));
  const outcomeNotice = $derived(runOutcomeNotice(run));
  const startActions = $derived(Array.from(new Set(startItems.map((item) => item.settings.originalAction))).map((action) => ({ action, count: startItems.filter((item) => item.settings.originalAction === action).length })));
  let dropZone = $state<HTMLDivElement>();
  let filesPanel = $state<HTMLElement | null>(null);
  let fileViewport = $state<HTMLElement | null>(null);
  let inputList = $state<HTMLElement | null>(null);
  let queueList = $state<HTMLElement | null>(null);
  let pathTextWidth = $state(0);
  let pathFont = $state("");
  let queuePathWidth = $state(0);
  let queuePathFont = $state("");
  let fileListHeight = $state(0);
  let dropActive = $state(false);
  let dropTarget = $state<GroupDropTarget | null>(null);
  let internalDragPath = $state<string | null>(null);
  let internalDragPaths: string[] = [];
  let lastInternalPoint: { x: number; y: number } | null = null;
  let internalGroupMoveOpen = $state(false);
  let internalGroupMoveTargets = $state<string[]>([]);
  let internalGroupMoveDestination = $state<DropDestination>({ kind: "files" });
  let groupCreateConflictOpen = $state(false);
  let groupCreatePanel = $state<"files" | "queue">("files");
  let groupCreateTargets = $state<string[]>([]);
  let groupCreateError = $state("");
  const dragSensors = [PointerSensor, KeyboardSensor];
  let duplicates = $state<DuplicateItem[]>([]);
  let settingsTab = $state("settings");
  let relatedEnabled = $state(true);
  let compressionIsDefault = $derived(archiveFormat === "7z" && compression === "Normal" && compressionSettings.method === "Automatic" && compressionSettings.dictionarySize === "Automatic" && compressionSettings.wordSize === "Automatic" && compressionSettings.ppmdMemory === "Automatic" && compressionSettings.ppmdOrder === "Automatic" && compressionSettings.solidMode === "Automatic");
  let processingIsDefault = $derived(parallel === 6 && compressionSettings.threads === "Automatic");
  let archivesAreDefault = $derived(archiveDestinationMode === "subfolder" && archiveSubfolder === "_ZIPBC_Archives" && customArchiveFolder === "" && conflictAction === "Rename new");
  let originalsAreDefault = $derived(originalAction === "Move to subfolder" && originalsSubfolder === "_ZIPBC_Originals");
  let tabSettingsAreDefault = $derived(settingsTab === "related" ? relatedEnabled : compressionIsDefault && processingIsDefault && archivesAreDefault && originalsAreDefault && confirmMoves && folderDropPreference === "ask");
  let settingsTrigger = $state<HTMLButtonElement | null>(null);
  let relatedTrigger = $state<HTMLButtonElement | null>(null);
  let tabIndicatorLeft = $state(0);
  let tabIndicatorWidth = $state(0);
  let tabIndicatorReady = $state(false);
  let tabMeasureFrame = 0;
  let compactSide = $state<"files" | "queue">("files");
  let compactView = $state<"files" | "settings" | "queue">("files");
  const minPanelWidth = MIN_PANEL_WIDTH;
  const maxPanelWidth = MAX_PANEL_WIDTH;
  const compressionOptions = [
    { value: "Store", label: "Store (0)" }, { value: "Fastest", label: "Fastest (1)" },
    { value: "Fast", label: "Fast (3)" }, { value: "Normal", label: "Normal (5)" },
    { value: "Max", label: "Maximum (7)" }, { value: "Ultra", label: "Ultra (9)" },
  ];
  const selectOptions = (values: readonly string[]) => values.map((value) => ({ value, label: value }));
  const formatOptions = archiveFormats.map((value) => ({ value, label: `.${value}` }));
  let methodOptions = $derived(selectOptions(methodsByFormat[archiveFormat]));
  const dictionaryOptions = selectOptions(dictionarySizes);
  const wordOptions = selectOptions(wordSizes);
  const memoryOptions = selectOptions(ppmdMemorySizes);
  const orderOptions = selectOptions(ppmdOrders);
  const solidOptions = selectOptions(solidModes);
  let threadOptions = $derived(selectOptions(compressionSettings.method === "LZMA" ? threadCounts.slice(0, 3) : threadCounts));
  const originalOptions = selectOptions(["Recycle Bin", "Move to subfolder", "Keep originals"]);
  const destinationOptions = [
    { value: "source", label: "Same folder as source" },
    { value: "subfolder", label: "Subfolder of source" },
    { value: "custom", label: "Custom folder" },
  ];
  const folderDropOptions = [
    { value: "ask", label: "Ask each time" }, { value: "folder", label: "Add as folders" },
    { value: "contents", label: "Add contents as group" }, { value: "recursive", label: "Add files recursively as group" },
  ];
  const conflictOptions = ["Rename new", "Skip", "Verify and reuse existing"].map((value) => ({ value, label: value }));

  function sectionsForPaths(items: string[], groupList: ItemGroup[]): { group: ItemGroup | null; paths: string[] }[] {
    const byPath = new Map<string, ItemGroup>();
    for (const group of groupList) for (const path of group.paths) byPath.set(path, group);
    const sections: { group: ItemGroup | null; paths: string[] }[] = [];
    const byGroup = new Map<string, { group: ItemGroup | null; paths: string[] }>();
    for (const path of items) {
      const group = byPath.get(path);
      if (!group) { sections.push({ group: null, paths: [path] }); continue; }
      let section = byGroup.get(group.id);
      if (!section) { section = { group, paths: [] }; byGroup.set(group.id, section); sections.push(section); }
      section.paths.push(path);
    }
    return sections;
  }
  let fileSections = $derived(sectionsForPaths(paths, groups));
  let queueSections = $derived(sectionsForPaths(queue.map((item) => item.path), groups));
  let queueByPath = $derived(new Map(queue.map((item) => [item.path, item])));

  function setCollapsedGroups(next: string[]) {
    collapsedGroups = next;
    if (!expansionStorageReady) { expansionError = "Could not restore group expansion state; changes won't be saved."; return; }
    try { saveCollapsedGroups(localStorage, next); expansionError = ""; }
    catch { expansionError = "Could not save group expansion state."; }
  }
  function toggleGroupExpanded(id: string) {
    setCollapsedGroups(collapsedGroups.includes(id) ? collapsedGroups.filter((entry) => entry !== id) : [...collapsedGroups, id]);
  }

  function updateGroups(next: ItemGroup[]): boolean {
    if (!groupStorageReady) { groupError = "Groups could not be restored; saved groups were retained."; return false; }
    try { saveGroups(localStorage, next); groups = next; groupError = ""; return true; }
    catch { groupError = "Could not save groups; no group changes were made."; return false; }
  }
  function separateGroupsAcrossPanels(): boolean {
    if (!groupStorageReady || !inputStorageReady || !queueStorageReady) return false;
    const files = new Set(paths);
    const queued = new Set(queue.map((item) => item.path));
    const next: ItemGroup[] = [];
    const inheritedCollapsedIds: string[] = [];
    let changed = false;
    let overlap = false;
    for (const group of groups) {
      if (group.paths.some((path) => files.has(path) && queued.has(path))) {
        overlap = true;
        next.push(group);
        continue;
      }
      const inFiles = group.paths.filter((path) => files.has(path));
      const inQueue = group.paths.filter((path) => queued.has(path));
      const missing = group.paths.filter((path) => !files.has(path) && !queued.has(path));
      if (inFiles.length && inQueue.length) {
        changed = true;
        next.push({ ...group, paths: [...inFiles, ...missing] });
        const newId = crypto.randomUUID();
        next.push({ id: newId, name: group.name, paths: inQueue });
        if (collapsedGroups.includes(group.id)) inheritedCollapsedIds.push(newId);
      } else next.push(group);
    }
    const merged: ItemGroup[] = [];
    const byPanelAndName = new Map<string, ItemGroup>();
    for (const group of next) {
      const inFiles = group.paths.some((path) => files.has(path));
      const inQueue = group.paths.some((path) => queued.has(path));
      if (inFiles === inQueue) { merged.push(group); continue; }
      const key = JSON.stringify([inFiles ? "files" : "queue", group.name]);
      const existing = byPanelAndName.get(key);
      if (existing) { existing.paths.push(...group.paths); changed = true; }
      else {
        const copy = { ...group, paths: [...group.paths] };
        byPanelAndName.set(key, copy);
        merged.push(copy);
      }
    }
    if (changed && !updateGroups(merged)) {
      pendingGroupSeparation = true;
      groupError = "Groups could not be updated. Retry organizing groups.";
      return false;
    }
    const remainingIds = new Set(merged.map((group) => group.id));
    const inherited = inheritedCollapsedIds.filter((id) => remainingIds.has(id));
    if (inherited.length) setCollapsedGroups([...collapsedGroups, ...inherited]);
    pendingGroupSeparation = overlap;
    if (overlap) groupError = "Some grouped items are in both panels. Finish moving them, then retry separating groups.";
    else if (!pendingGroupCleanup.length) groupError = "";
    return !overlap;
  }
  function requestCreateGroup(panel: "files" | "queue") {
    if (!groupStorageReady) { groupError = "Groups could not be restored; saved groups were retained."; return; }
    if (pendingGroupSeparation || pendingGroupCleanup.length) { groupError = "Resolve the saved group issue before creating a group."; return; }
    const selected = panel === "files" ? paths.filter((path) => selectedPathSet.has(path)) : queue.filter((item) => selectedQueueIdSet.has(item.id)).map((item) => item.path);
    if (!selected.length) return;
    const selectedSet = new Set(selected);
    if (groups.some((group) => group.paths.some((path) => selectedSet.has(path)))) {
      groupCreatePanel = panel; groupCreateTargets = selected; groupCreateError = ""; groupCreateConflictOpen = true;
      return;
    }
    createGroupFromPaths(panel, selected);
  }
  function createGroupFromPaths(panel: "files" | "queue", selected: string[]): boolean {
    if (!selected.length) return false;
    const names = new Set(groups.map((group) => group.name));
    let number = 1;
    while (names.has(`Group ${number}`)) number += 1;
    const selectedSet = new Set(selected);
    const next = groups.map((group) => ({ ...group, paths: group.paths.filter((path) => !selectedSet.has(path)) })).filter((group) => group.paths.length);
    if (updateGroups([...next, { id: crypto.randomUUID(), name: `Group ${number}`, paths: selected }])) {
      if (panel === "files") selectedPaths = selectedPaths.filter((path) => !selectedSet.has(path));
      else {
        const groupedIds = new Set(queue.filter((item) => selectedSet.has(item.path)).map((item) => item.id));
        selectedQueueIds = selectedQueueIds.filter((id) => !groupedIds.has(id));
      }
      return true;
    }
    return false;
  }
  function groupConflictPaths(mode: "combine" | "loose"): string[] {
    const panelPaths = groupCreatePanel === "files" ? paths : queue.map((item) => item.path);
    const selected = new Set(groupCreateTargets);
    const grouped = new Set(groups.flatMap((group) => group.paths));
    if (mode === "loose") return panelPaths.filter((path) => selected.has(path) && !grouped.has(path));
    const affected = groups.filter((group) => group.paths.some((path) => selected.has(path)));
    const combined = new Set([...groupCreateTargets, ...affected.flatMap((group) => group.paths)]);
    return panelPaths.filter((path) => combined.has(path));
  }
  function resolveGroupCreate(mode: "combine" | "loose") {
    const candidates = groupConflictPaths(mode);
    if (!candidates.length) { groupCreateError = "There are no loose items to group."; return; }
    if (createGroupFromPaths(groupCreatePanel, candidates)) groupCreateConflictOpen = false;
    else groupCreateError = groupError || "Could not create the group.";
  }
  function ungroup(group: ItemGroup, panelPaths: string[]) {
    const current = new Set(panelPaths);
    updateGroups(groups.map((entry) => entry.id === group.id ? { ...entry, paths: entry.paths.filter((path) => !current.has(path)) } : entry).filter((entry) => entry.paths.length));
  }
  function renameGroup(id: string, name: string): boolean {
    if (pendingGroupSeparation) { groupError = "Separate groups before renaming them."; return false; }
    if (!updateGroups(groups.map((group) => group.id === id ? { ...group, name } : group))) return false;
    separateGroupsAcrossPanels();
    return true;
  }
  function selectGroup(panel: "files" | "queue", groupPaths: string[], select: boolean) {
    const targets = new Set(groupPaths);
    if (panel === "files") selectedPaths = select ? [...new Set([...selectedPaths, ...groupPaths])] : selectedPaths.filter((path) => !targets.has(path));
    else {
      const ids = queue.filter((item) => targets.has(item.path)).map((item) => item.id);
      const idSet = new Set(ids);
      selectedQueueIds = select ? [...new Set([...selectedQueueIds, ...ids])] : selectedQueueIds.filter((id) => !idSet.has(id));
    }
  }
  function requestGroupRemoval(panel: "files" | "queue", groupPaths: string[], selectedOnly: boolean) {
    const targets = new Set(groupPaths);
    if (panel === "files") {
      const selected = paths.filter((path) => targets.has(path) && (!selectedOnly || selectedPathSet.has(path)));
      if (!selected.length) return;
      inputRemovalTargets = selected; inputRemovalMode = selectedOnly ? "selected" : "group"; inputRemovalError = ""; inputRemovalOpen = true;
    } else {
      const selected = queue.filter((item) => targets.has(item.path) && (!selectedOnly || selectedQueueIdSet.has(item.id))).map((item) => item.id);
      if (!selected.length) return;
      queueRemovalTargets = selected; queueRemovalAllGroup = !selectedOnly; queueRemovalError = ""; queueRemovalOpen = true;
    }
  }

  function resetCompression() {
    archiveFormat = "7z";
    compression = "Normal";
    compressionSettings = { ...defaultCompressionOptions(), threads: compressionSettings.threads };
  }
  function resetProcessing() { parallel = 6; compressionSettings.threads = "Automatic"; }
  function resetArchives() { archiveDestinationMode = "subfolder"; archiveSubfolder = "_ZIPBC_Archives"; customArchiveFolder = ""; conflictAction = "Rename new"; }
  function resetOriginals() { originalAction = "Move to subfolder"; originalsSubfolder = "_ZIPBC_Originals"; }
  function resetCurrentTabSettings() {
    if (settingsTab === "related") { relatedEnabled = true; return; }
    resetCompression(); resetProcessing(); resetArchives(); resetOriginals(); confirmMoves = true; folderDropPreference = "ask";
  }

  let pendingSettings: SettingsSnapshot | null = null;
  let settingsTimer: ReturnType<typeof setTimeout> | undefined;

  function flushSettings() {
    if (settingsTimer !== undefined) clearTimeout(settingsTimer);
    settingsTimer = undefined;
    if (!pendingSettings) return;
    try { saveSettings(localStorage, pendingSettings); pendingSettings = null; settingsError = ""; }
    catch { settingsError = "Could not save settings."; }
  }

  onMount(() => {
    try {
      const saved = loadSettings(localStorage);
      if (saved) {
        compression = saved.compression;
        archiveFormat = saved.archiveFormat ?? "7z";
        compressionSettings = { ...saved.compressionOptions };
        parallel = saved.parallel ?? undefined;
        originalAction = saved.originalAction;
        originalsSubfolder = saved.originalsSubfolder;
        archiveDestinationMode = saved.archiveDestinationMode;
        archiveSubfolder = saved.archiveSubfolder;
        customArchiveFolder = saved.customArchiveFolder;
        conflictAction = saved.conflictAction;
        relatedEnabled = saved.relatedEnabled;
        confirmMoves = saved.confirmMoves ?? true;
        folderDropPreference = saved.folderDropPreference ?? "ask";
        settingsTab = saved.settingsTab;
      }
      settingsStorageReady = true;
    } catch { settingsError = "Could not restore settings; saved data was retained."; }
    window.addEventListener("pagehide", flushSettings);
    return () => { window.removeEventListener("pagehide", flushSettings); flushSettings(); };
  });

  $effect(() => {
    if (!settingsStorageReady) return;
    pendingSettings = {
      compression, archiveFormat, compressionOptions: { ...compressionSettings },
      parallel: typeof parallel === "number" && Number.isFinite(parallel) ? parallel : null,
      originalAction, originalsSubfolder, archiveDestinationMode, archiveSubfolder,
      customArchiveFolder, conflictAction, relatedEnabled, settingsTab, confirmMoves, folderDropPreference,
    };
    if (settingsTimer !== undefined) clearTimeout(settingsTimer);
    settingsTimer = setTimeout(flushSettings, 250);
  });

  onMount(() => {
    try {
      const saved = loadPanelWidths(localStorage);
      if (saved) { leftWidth = saved.left; rightWidth = saved.right; }
    } catch {
      widthError = "Could not restore panel widths.";
    }
  });

  $effect(() => {
    if (settingsStorageReady && !methodsByFormat[archiveFormat].includes(compressionSettings.method)) {
      compressionSettings.method = "Automatic";
    }
  });

  $effect(() => {
    if (compressionSettings.method === "LZMA" && !["Automatic", "1", "2"].includes(compressionSettings.threads)) {
      compressionSettings.threads = "Automatic";
    }
  });

  $effect(() => {
    const list = inputList;
    if (!list) return;
    let frame = 0;
    function measure() {
      if (frame) cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = 0;
        const content = list?.closest<HTMLElement>(".panel-content");
        if (content) {
          const contentStyle = getComputedStyle(content);
          fileListHeight = (list?.scrollHeight ?? 0) + (parseFloat(contentStyle.paddingTop) || 0) + (parseFloat(contentStyle.paddingBottom) || 0);
        }
        const text = list?.querySelector<HTMLElement>(".input-path");
        if (!text) return;
        const style = getComputedStyle(text);
        pathFont = style.font;
        pathTextWidth = text.clientWidth;
      });
    }
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    measure();
    return () => { observer.disconnect(); if (frame) cancelAnimationFrame(frame); };
  });

  $effect(() => {
    const list = queueList;
    if (!list) return;
    let frame = 0;
    function measure() {
      if (frame) cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = 0;
        const text = list?.querySelector<HTMLElement>(".queue-path");
        if (!text) return;
        queuePathFont = getComputedStyle(text).font;
        queuePathWidth = text.clientWidth;
      });
    }
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    measure();
    return () => { observer.disconnect(); if (frame) cancelAnimationFrame(frame); };
  });

  onMount(() => {
    let disposed = false;
    dropHandlerActive = true;
    let unlisten: UnlistenFn | undefined;
    try { groups = loadGroups(localStorage); groupStorageReady = true; }
    catch { groupError = "Could not restore groups; saved data was retained."; }
    try { collapsedGroups = loadCollapsedGroups(localStorage); expansionStorageReady = true; }
    catch { expansionError = "Could not restore group expansion state; saved data was retained."; }
    try { paths = [...new Set(loadPaths(localStorage))]; selectedPaths = []; }
    catch { inputStorageReady = false; operationError = "Could not restore selected files; their saved data was retained."; }
    try {
      const savedQueue = loadQueue(localStorage);
      const uniqueQueue = uniqueQueueByPath(savedQueue);
      if (uniqueQueue.length !== savedQueue.length) saveQueue(localStorage, uniqueQueue);
      queue = uniqueQueue;
    }
    catch { queueStorageReady = false; operationError = "Could not restore the queue; its saved data was retained."; }

    if (groupStorageReady && inputStorageReady && queueStorageReady) {
      forgetRemovedPaths(groups.flatMap((group) => group.paths));
      separateGroupsAcrossPanels();
    }

    if (inputStorageReady && queueStorageReady) {
      try {
        const saved = loadSelections(localStorage) ?? loadSelections(sessionStorage);
        if (saved) {
          const checkedFiles = new Set(saved.selectedFiles);
          const checkedQueue = new Set(saved.selectedQueueIds);
          selectedPaths = paths.filter((path) => checkedFiles.has(path));
          selectedQueueIds = queue.filter((item) => checkedQueue.has(item.id)).map((item) => item.id);
          queueSelectionMode = queue.length > 0 && saved.queueSelectionMode;
        }
        selectionStorageReady = true;
      } catch {
        selectionError = "Could not restore saved selections.";
      }
    }

    try {
      const saved = loadDialogSession(sessionStorage);
      if (saved?.kind === "drop") {
        activeDrop = { paths: saved.paths, destination: saved.destination ?? { kind: "files" }, choice: saved.choice, looseChoice: saved.looseChoice ?? (saved.choice ? "separate" : null) };
        incomingDrops = saved.pending.map((item) => Array.isArray(item) ? { paths: item, destination: { kind: "files" as const } } : item);
        folderChoiceDraft = saved.draft ?? "folder";
        looseChoiceDraft = saved.looseDraft ?? "separate";
      } else if (saved?.kind === "clearQueue") clearQueueOpen = true;
      else if (saved?.kind === "move") { moveDirection = saved.direction; moveTargets = saved.targets; skipMovePrompt = saved.skip; moveConfirmOpen = true; }
      else if (saved?.kind === "groupMove") { internalGroupMoveTargets = saved.targets; internalGroupMoveDestination = saved.destination; internalGroupMoveOpen = true; }
      else if (saved?.kind === "groupCreate") { groupCreatePanel = saved.panel; groupCreateTargets = saved.targets; groupCreateConflictOpen = true; }
      else if (saved?.kind === "queueRemoval") { queueRemovalTargets = saved.targets; queueRemovalAllGroup = saved.allGroup; queueRemovalOpen = true; }
      else if (saved?.kind === "inputRemoval") { inputRemovalTargets = saved.targets; inputRemovalMode = saved.mode; inputRemovalOpen = true; }
      else if (saved?.kind === "duplicates") { duplicates = saved.items; duplicateDialogOpen = true; }
      dialogSessionReady = true;
      if (activeDrop) void drainDroppedPaths();
    } catch { dialogSessionError = "Could not restore the open dialog; its saved state was retained."; }

    getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "leave") { dropActive = false; dropTarget = null; return; }
      const target = resolveGroupDropTarget({ position: payload.position, scale: window.devicePixelRatio, area: filesPanel, viewport: fileViewport, list: inputList, dropArea: dropZone });
      if (payload.type === "drop") {
        dropActive = false; dropTarget = null;
        if (!target) return;
        if (!inputStorageReady) { operationError = "Selected files could not be restored; adding files is unavailable."; return; }
        void enqueueDroppedPaths(payload.paths, destinationOf(target));
      } else {
        dropTarget = target;
        dropActive = target?.kind === "files";
      }
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(() => {
      if (!disposed) operationError = "Could not enable file drag and drop.";
    });
    return () => { disposed = true; dropHandlerActive = false; finishFolderChoice(null); unlisten?.(); };
  });

  $effect(() => {
    if (!selectionStorageReady || !inputStorageReady || !queueStorageReady) return;
    const snapshot = {
      files: [...paths],
      selectedFiles: [...selectedPaths],
      queueIds: queue.map((item) => item.id),
      selectedQueueIds: [...selectedQueueIds],
      queueSelectionMode,
    };
    try { saveSelections(localStorage, snapshot); selectionError = ""; }
    catch { selectionError = "Could not save selections."; }
  });

  let journalTimer: ReturnType<typeof setTimeout> | undefined;
  function flushSessionJournal() {
    if (journalTimer !== undefined) clearTimeout(journalTimer);
    journalTimer = undefined;
    if (!groupStorageReady || !inputStorageReady || !queueStorageReady || !selectionStorageReady || !expansionStorageReady) return;
    try { saveCurrentSession(localStorage, captureSessionSnapshot(localStorage)); sessionJournalError = ""; }
    catch { sessionJournalError = "Could not save the session recovery copy."; }
  }
  $effect(() => {
    if (!groupStorageReady || !inputStorageReady || !queueStorageReady || !selectionStorageReady || !expansionStorageReady) return;
    paths; queue; groups; collapsedGroups; selectedPaths; selectedQueueIds; queueSelectionMode;
    if (journalTimer !== undefined) clearTimeout(journalTimer);
    journalTimer = setTimeout(flushSessionJournal, 300);
  });
  onMount(() => {
    window.addEventListener("pagehide", flushSessionJournal);
    return () => { window.removeEventListener("pagehide", flushSessionJournal); flushSessionJournal(); };
  });

  $effect(() => {
    if (!dialogSessionReady) return;
    let snapshot: DialogSession | null = null;
    if (activeDrop) snapshot = { kind: "drop", paths: [...activeDrop.paths], destination: activeDrop.destination, choice: activeDrop.choice, draft: folderChoiceDraft, looseChoice: activeDrop.looseChoice, looseDraft: looseChoiceDraft, remember: false, pending: incomingDrops.map((batch) => ({ paths: [...batch.paths], destination: batch.destination })) };
    else if (clearQueueOpen) snapshot = { kind: "clearQueue" };
    else if (moveConfirmOpen) snapshot = { kind: "move", direction: moveDirection, targets: [...moveTargets], skip: skipMovePrompt };
    else if (internalGroupMoveOpen) snapshot = { kind: "groupMove", targets: [...internalGroupMoveTargets], destination: internalGroupMoveDestination };
    else if (groupCreateConflictOpen) snapshot = { kind: "groupCreate", panel: groupCreatePanel, targets: [...groupCreateTargets] };
    else if (queueRemovalOpen) snapshot = { kind: "queueRemoval", targets: [...queueRemovalTargets], allGroup: queueRemovalAllGroup };
    else if (inputRemovalOpen) snapshot = { kind: "inputRemoval", targets: [...inputRemovalTargets], mode: inputRemovalMode };
    else if (duplicateDialogOpen && duplicates.length) snapshot = { kind: "duplicates", items: duplicates.map((item) => ({ ...item })) };
    try { saveDialogSession(sessionStorage, snapshot); dialogSessionError = ""; }
    catch { dialogSessionError = "Could not save the open dialog for hot reload."; }
  });

  function updateInputs(next: string[]): boolean {
    if (!groupStorageReady) { operationError = "Groups could not be restored; file list changes are unavailable."; return false; }
    try {
      savePaths(localStorage, next);
      paths = next;
      const remaining = new Set(next);
      selectedPaths = selectedPaths.filter((path) => remaining.has(path));
      operationError = "";
      return true;
    } catch { operationError = "Could not save selected files; no changes were made."; return false; }
  }

  type FolderGroup = { name: string; paths: string[] };
  type FolderChoice = "folder" | "contents" | "recursive";
  type LooseChoice = "separate" | "group";
  type DropChoice = { folder: FolderChoice; loose: LooseChoice };

  function finishFolderChoice(choice: DropChoice | null) {
    const resolve = folderChoiceResolver;
    folderChoiceResolver = null;
    folderChoiceOpen = false;
    if (choice && activeDrop) { activeDrop.choice = choice.folder; activeDrop.looseChoice = choice.loose; }
    resolve?.(choice);
  }

  async function enqueueDroppedPaths(dropped: string[], destination: DropDestination) {
    if (!dropped.length) return;
    incomingDrops.push({ paths: [...dropped], destination });
    await drainDroppedPaths();
  }

  async function drainDroppedPaths() {
    if (processingDrops) return;
    processingDrops = true;
    try {
      while (dropHandlerActive && (activeDrop || incomingDrops.length)) {
        if (!activeDrop) {
          const batch = incomingDrops.shift();
          if (!batch) break;
          folderChoiceDraft = folderDropPreference === "ask" ? "folder" : folderDropPreference;
          looseChoiceDraft = "separate";
          activeDrop = { paths: batch.paths, destination: batch.destination, choice: null, looseChoice: null };
        }
        await processDroppedPaths(activeDrop.paths, activeDrop.destination, activeDrop.choice, activeDrop.looseChoice);
        if (dropHandlerActive) activeDrop = null;
      }
    } finally { processingDrops = false; folderScanning = false; }
  }

  function destinationAvailable(destination: DropDestination): boolean {
    if (destination.kind === "group") {
      const group = groups.find((item) => item.id === destination.groupId);
      const files = new Set(paths);
      return !!group && group.paths.some((path) => files.has(path));
    }
    if (destination.kind === "between" && destination.beforePath !== null) return fileSections.some((section) => section.paths[0] === destination.beforePath);
    return true;
  }

  function moveFilesWithinPanel(requested: string[], destination: DropDestination) {
    if (!inputStorageReady || !queueStorageReady || !groupStorageReady || pendingGroupCleanup.length || pendingGroupSeparation) {
      operationError = "Resolve the saved group issue before moving items.";
      return;
    }
    if (!destinationAvailable(destination)) { operationError = "The drop target changed. Try moving the items again."; return; }
    const requestedSet = new Set(requested);
    const displayOrder = fileSections.flatMap((section) => section.paths);
    const moving = displayOrder.filter((path) => requestedSet.has(path));
    if (!moving.length) return;
    const movingSet = new Set(moving);
    if (destination.kind === "between" && destination.beforePath && movingSet.has(destination.beforePath)) return;
    const targetGroup = destination.kind === "group" ? groups.find((group) => group.id === destination.groupId) : undefined;
    if (targetGroup && moving.every((path) => targetGroup.paths.includes(path))) return;
    const remaining = displayOrder.filter((path) => !movingSet.has(path));
    let insertAt = remaining.length;
    if (destination.kind === "between" && destination.beforePath !== null) {
      insertAt = remaining.indexOf(destination.beforePath);
      if (insertAt < 0) { operationError = "The drop target changed. Try moving the items again."; return; }
    } else if (targetGroup) {
      const existing = new Set(targetGroup.paths);
      let last = -1;
      for (let index = remaining.length - 1; index >= 0; index--) if (existing.has(remaining[index])) { last = index; break; }
      if (last >= 0) insertAt = last + 1;
      else {
        const first = displayOrder.findIndex((path) => existing.has(path));
        const following = displayOrder.slice(Math.max(first, 0)).find((path) => !movingSet.has(path));
        insertAt = following === undefined ? remaining.length : remaining.indexOf(following);
      }
    }
    const nextPaths = [...remaining.slice(0, insertAt), ...moving, ...remaining.slice(insertAt)];
    const nextGroups = groups.map((group) => ({ ...group, paths: group.paths.filter((path) => !movingSet.has(path)) }));
    if (destination.kind === "group") nextGroups.find((group) => group.id === destination.groupId)?.paths.push(...moving);
    const keptGroups = nextGroups.filter((group) => group.paths.length);
    try {
      saveGroups(localStorage, keptGroups);
      try { savePaths(localStorage, nextPaths); }
      catch (error) {
        try { saveGroups(localStorage, groups); }
        catch { groupStorageReady = false; operationError = "Could not save the move or restore group data. Restart and review the lists."; return; }
        throw error;
      }
      groups = keptGroups;
      paths = nextPaths;
      operationError = "";
    } catch { operationError = "Could not save the move; the lists were retained."; }
  }

  type DragProviderProps = ComponentProps<typeof DragDropProvider>;
  const onInternalDragStart: NonNullable<DragProviderProps["onDragStart"]> = (event) => {
    const source = event.operation.source;
    const path = source?.type === FILE_DRAG_TYPE ? source.data.path : undefined;
    if (typeof path !== "string") return;
    dropTarget = null;
    lastInternalPoint = null;
    internalDragPath = path;
    internalDragPaths = selectedPathSet.has(path) ? paths.filter((item) => selectedPathSet.has(item)) : [path];
  };
  const onInternalDragMove: NonNullable<DragProviderProps["onDragMove"]> = (event) => {
    if (!internalDragPath) return;
    const native = event.nativeEvent;
    const current = event.operation.position.current;
    let position = native instanceof MouseEvent ? { x: native.clientX, y: native.clientY } : event.to ?? (event.by ? { x: current.x + event.by.x, y: current.y + event.by.y } : current);
    if (native instanceof KeyboardEvent && fileViewport) {
      const bounds = fileViewport.getBoundingClientRect();
      if (position.y < bounds.top + 20) fileViewport.scrollBy({ top: -48 });
      else if (position.y > bounds.bottom - 20) fileViewport.scrollBy({ top: 48 });
      position = { x: Math.max(bounds.left + 1, Math.min(position.x, bounds.right - 1)), y: Math.max(bounds.top + 1, Math.min(position.y, bounds.bottom - 1)) };
    }
    lastInternalPoint = position;
    dropTarget = resolveGroupDropTarget({ position, scale: 1, area: filesPanel, viewport: fileViewport, list: inputList, dropArea: dropZone });
    dropActive = dropTarget?.kind === "files";
  };
  const onInternalDragEnd: NonNullable<DragProviderProps["onDragEnd"]> = (event) => {
    if (!internalDragPath) return;
    const native = event.nativeEvent;
    const target = native instanceof MouseEvent
      ? resolveGroupDropTarget({ position: { x: native.clientX, y: native.clientY }, scale: 1, area: filesPanel, viewport: fileViewport, list: inputList, dropArea: dropZone })
      : lastInternalPoint ? resolveGroupDropTarget({ position: lastInternalPoint, scale: 1, area: filesPanel, viewport: fileViewport, list: inputList, dropArea: dropZone }) : null;
    const moving = [...internalDragPaths];
    internalDragPath = null; internalDragPaths = []; lastInternalPoint = null; dropTarget = null; dropActive = false;
    if (event.canceled || !target) return;
    const destination = destinationOf(target);
    if (destination.kind === "group") {
      internalGroupMoveTargets = moving;
      internalGroupMoveDestination = destination;
      internalGroupMoveOpen = true;
    } else moveFilesWithinPanel(moving, destination);
  };

  $effect(() => {
    const viewport = fileViewport;
    if (!internalDragPath || !viewport) return;
    let frame = 0;
    function onScroll() {
      if (frame) cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (lastInternalPoint) dropTarget = resolveGroupDropTarget({ position: lastInternalPoint, scale: 1, area: filesPanel, viewport, list: inputList, dropArea: dropZone });
      });
    }
    viewport.addEventListener("scroll", onScroll, { passive: true });
    return () => { viewport.removeEventListener("scroll", onScroll); if (frame) cancelAnimationFrame(frame); };
  });

  async function processDroppedPaths(dropped: string[], destination: DropDestination, restoredChoice: FolderChoice | null, restoredLooseChoice: LooseChoice | null) {
    try {
      operationError = "";
      folderScanning = true;
      const classified = await invoke<[string, boolean][]>("classify_dropped_paths", { paths: dropped });
      if (!dropHandlerActive) return;
      folderScanning = false;
      const hasFolders = classified.some(([, directory]) => directory);
      const loosePaths = classified.filter(([, directory]) => !directory).map(([path]) => path);
      let choice: FolderChoice = restoredChoice ?? (folderDropPreference === "ask" ? "folder" : folderDropPreference);
      let looseChoice: LooseChoice = restoredLooseChoice ?? "separate";
      if (hasFolders) {
        try { await getCurrentWindow().setFocus(); foregroundError = ""; }
        catch { foregroundError = "Could not bring the app to the foreground."; }
        if (!dropHandlerActive) return;
      }
      if (!destinationAvailable(destination)) { operationError = "The drop target is no longer available. Drop the items again."; return; }
      showGroupConfirmation = destination.kind === "group" && (!restoredChoice || !restoredLooseChoice);
      destinationGroupName = destination.kind === "group" ? groups.find((group) => group.id === destination.groupId)?.name ?? "group" : "";
      showLooseChoices = destination.kind !== "group" && loosePaths.length > 1 && !restoredLooseChoice;
      showFolderChoices = hasFolders && !restoredChoice && (folderDropPreference === "ask" || showLooseChoices);
      if (showGroupConfirmation || showFolderChoices || showLooseChoices) {
        if (!showFolderChoices) folderChoiceDraft = choice;
        const result = await new Promise<DropChoice | null>((resolve) => { folderChoiceResolver = resolve; folderChoiceOpen = true; });
        if (!dropHandlerActive || !result) return;
        choice = result.folder;
        looseChoice = result.loose;
      }
      if (activeDrop) { activeDrop.choice = choice; activeDrop.looseChoice = looseChoice; }
      const candidates: string[] = [];
      const folderGroups: FolderGroup[] = [];
      let skippedLinks = 0;
      let emptyFolders = 0;
      folderScanning = true;
      for (const [path, directory] of classified) {
        if (!directory || choice === "folder") { candidates.push(path); continue; }
        const [entries, skipped] = await invoke<[string[], number]>("list_dropped_folder", { path, recursive: choice === "recursive" });
        if (!dropHandlerActive) return;
        skippedLinks += skipped;
        if (!entries.length) emptyFolders += 1;
        if (candidates.length + entries.length > 100_000) throw new Error("Too many items in this drop; try smaller batches.");
        candidates.push(...entries);
        folderGroups.push({ name: path, paths: entries });
      }
      if (destination.kind !== "group" && looseChoice === "group" && loosePaths.length) {
        const names = new Set([...groups.map((group) => group.name), ...folderGroups.map((group) => group.name)]);
        let number = 1;
        while (names.has(`Group ${number}`)) number += 1;
        folderGroups.unshift({ name: `Group ${number}`, paths: loosePaths });
      }
      if (!dropHandlerActive) return;
      folderScanning = false;
      if (!destinationAvailable(destination)) { operationError = "The drop target changed. Drop the items again."; return; }
      await appendDroppedPaths(candidates, folderGroups, destination);
      if (!operationError && (skippedLinks || emptyFolders)) {
        operationError = [skippedLinks ? `${skippedLinks} links skipped` : "", emptyFolders ? `${emptyFolders} folders had no items to add` : ""].filter(Boolean).join("; ") + ".";
      }
    } catch (error) {
      if (dropHandlerActive) operationError = `Could not add dropped items: ${String(error)}`;
    } finally { folderScanning = false; }
  }

  async function appendDroppedPaths(dropped: string[], folderGroups: FolderGroup[] = [], destination: DropDestination = { kind: "files" }) {
    if (!queueStorageReady) { operationError = "The saved queue could not be restored; adding files is unavailable."; return; }
    if (dropped.some((path) => pendingGroupCleanup.includes(path))) {
      forgetRemovedPaths(pendingGroupCleanup);
      if (pendingGroupCleanup.length) { operationError = "Retry group cleanup before adding these items again."; return; }
    }
    const previous = new Set(paths);
    const seen = new Set(paths);
    const queued = new Set(queue.map((item) => item.path));
    const added: string[] = [];
    const skipped: DuplicateItem[] = [];
    for (const path of dropped) {
      if (!path) continue;
      if (queued.has(path)) skipped.push({ path, reason: "Already in Queue" });
      else if (seen.has(path)) skipped.push({ path, reason: previous.has(path) ? "Already in Files" : "Repeated in this drop" });
      else { added.push(path); seen.add(path); }
    }
    if (skipped.length) duplicates = skipped;
    if (!added.length) return;
    if (!destinationAvailable(destination)) { operationError = "The drop target changed. Drop the items again."; return; }
    let insertAt = paths.length;
    if (destination.kind === "between" && destination.beforePath !== null) insertAt = paths.indexOf(destination.beforePath);
    if (destination.kind === "group") {
      const members = new Set(groups.find((group) => group.id === destination.groupId)?.paths ?? []);
      for (let index = paths.length - 1; index >= 0; index--) if (members.has(paths[index])) { insertAt = index + 1; break; }
    }
    const next = [...paths.slice(0, insertAt), ...added, ...paths.slice(insertAt)];
    if (!updateInputs(next)) return;
    const addedSet = new Set(added);
    const filesSet = new Set(next);
    const grouped = new Set<string>();
    const createdGroupIds: string[] = [];
    const nextGroups = groups.map((group) => ({ ...group, paths: [...group.paths] }));
    if (destination.kind === "group") {
      const target = nextGroups.find((group) => group.id === destination.groupId);
      if (target) { target.paths.push(...added); for (const path of added) grouped.add(path); }
    }
    for (const folder of destination.kind === "group" ? [] : folderGroups) {
      const members: string[] = [];
      for (const path of folder.paths) {
        if (addedSet.has(path) && !grouped.has(path)) { grouped.add(path); members.push(path); }
      }
      if (!members.length) continue;
      const existing = nextGroups.find((group) => group.name === folder.name && group.paths.some((path) => filesSet.has(path)));
      if (existing) existing.paths.push(...members);
      else {
        const id = crypto.randomUUID();
        nextGroups.push({ id, name: folder.name, paths: members });
        createdGroupIds.push(id);
      }
    }
    if (grouped.size) {
      if (!updateGroups(nextGroups)) operationError = "Items were added, but their groups could not be saved. You can group them manually.";
      else if (createdGroupIds.length) setCollapsedGroups([...collapsedGroups, ...createdGroupIds]);
    }
    await tick();
    if (fileViewport && destination.kind === "files") fileViewport.scrollTop = fileViewport.scrollHeight;
  }

  export function clearInputs() {
    if (!inputStorageReady) { operationError = "Selected files could not be restored; their saved data was retained."; return; }
    requestInputRemoval("all");
  }

  function requestInputRemoval(mode: "selected" | "all") {
    if (!inputStorageReady) return;
    const targets = mode === "all" ? [...paths] : paths.filter((path) => selectedPathSet.has(path));
    if (!targets.length) return;
    inputRemovalMode = mode;
    inputRemovalTargets = targets;
    inputRemovalError = "";
    inputRemovalOpen = true;
  }

  function confirmInputRemoval() {
    const targets = new Set(inputRemovalTargets);
    if (updateInputs(paths.filter((path) => !targets.has(path)))) { inputRemovalOpen = false; forgetRemovedPaths(inputRemovalTargets); }
    else inputRemovalError = operationError || "Could not update the file list.";
  }

  function setSelected(path: string, checked: boolean) {
    selectedPaths = checked ? [...selectedPaths, path] : selectedPaths.filter((item) => item !== path);
  }

  function selectFileFromClick(path: string, checked: boolean, shift: boolean) {
    if (shift) {
      const visible = fileSections.flatMap((section) => section.group && collapsedGroups.includes(section.group.id) ? [] : section.paths);
      selectedPaths = applyRangeSelection(visible, selectedPaths, fileSelectionAnchor, path, checked);
      if (!fileSelectionAnchor || !visible.includes(fileSelectionAnchor)) fileSelectionAnchor = path;
    } else { setSelected(path, checked); fileSelectionAnchor = path; }
  }

  function updateQueue(next: QueueItem[]): boolean {
    if (queueLocked) { operationError = "Wait for the queue operation to finish before changing queued items."; return false; }
    if (!groupStorageReady) { operationError = "Groups could not be restored; queue changes are unavailable."; return false; }
    if (!queueStorageReady) { operationError = "The saved queue could not be restored; it was retained."; return false; }
    try {
      saveQueue(localStorage, next);
      queue = next;
      const remaining = new Set(next.map((item) => item.id));
      selectedQueueIds = selectedQueueIds.filter((id) => remaining.has(id));
      if (!next.length) queueSelectionMode = false;
      operationError = "";
      return true;
    }
    catch { operationError = "Could not save the queue; no queue changes were made."; return false; }
  }

  function requestQueueRemoval() {
    if (!queueStorageReady || !selectedQueueIds.length) return;
    queueRemovalTargets = [...selectedQueueIds];
    queueRemovalAllGroup = false;
    queueRemovalError = "";
    queueRemovalOpen = true;
  }

  function confirmQueueRemoval() {
    const targets = new Set(queueRemovalTargets);
    const removedPaths = queue.filter((item) => targets.has(item.id)).map((item) => item.path);
    if (updateQueue(queue.filter((item) => !targets.has(item.id)))) { queueRemovalOpen = false; forgetRemovedPaths(removedPaths); }
    else queueRemovalError = operationError || "Could not update the queue.";
  }

  function forgetRemovedPaths(removedPaths: string[]) {
    const remaining = new Set([...paths, ...queue.map((item) => item.path)]);
    const removed = new Set([...pendingGroupCleanup, ...removedPaths].filter((path) => !remaining.has(path)));
    if (!removed.size || !groups.some((group) => group.paths.some((path) => removed.has(path)))) { if (pendingGroupCleanup.length) groupError = ""; pendingGroupCleanup = []; return; }
    if (updateGroups(groups.map((group) => ({ ...group, paths: group.paths.filter((path) => !removed.has(path)) })).filter((group) => group.paths.length))) pendingGroupCleanup = [];
    else { pendingGroupCleanup = [...removed]; groupError = "Items were removed from the list, but group cleanup failed. Retry group cleanup."; }
  }

  function addToQueue() {
    requestMove("queue", paths.filter((path) => selectedPathSet.has(path)));
  }

  function requestMove(direction: "queue" | "files", targets: string[]) {
    if (queueLocked) { operationError = "Wait for the queue operation to finish before moving queue items."; return; }
    if (!targets.length || !inputStorageReady || !queueStorageReady) return;
    moveDirection = direction;
    moveTargets = [...targets];
    skipMovePrompt = false;
    if (confirmMoves) moveConfirmOpen = true;
    else confirmMove();
  }

  function confirmMove() {
    if (skipMovePrompt) confirmMoves = false;
    moveConfirmOpen = false;
    if (moveDirection === "queue") movePathsToQueue(moveTargets);
    else moveQueueItemsToFiles(moveTargets);
  }

  function movePathsToQueue(requestedPaths: string[]) {
    if (queueLocked) { operationError = "Wait for the queue operation to finish before changing queued items."; return; }
    if (!inputStorageReady || !queueStorageReady || !requestedPaths.length) return;
    if (typeof parallel !== "number" || !Number.isInteger(parallel) || parallel < 1 || parallel > 6) {
      operationError = "Parallel jobs must be a whole number between 1 and 6.";
      return;
    }
    if (originalAction === "Move to subfolder" && !validSubfolderName(originalsSubfolder)) {
      operationError = "Enter a valid subfolder name without slashes or invalid Windows characters.";
      return;
    }
    if (archiveDestinationMode === "subfolder" && !validSubfolderName(archiveSubfolder)) {
      operationError = "Enter a valid archive subfolder name.";
      return;
    }
    if (archiveDestinationMode === "custom" && !validAbsoluteFolder(customArchiveFolder)) {
      operationError = "Enter a full path for the custom archive folder.";
      return;
    }
    try {
      const archiveDestination: ArchiveDestination = archiveDestinationMode === "subfolder"
        ? { mode: "subfolder", path: archiveSubfolder }
        : archiveDestinationMode === "custom" ? { mode: "custom", path: customArchiveFolder } : { mode: "source" };
      if (!isArchiveFormat(archiveFormat) || !methodsByFormat[archiveFormat].includes(compressionSettings.method)) {
        operationError = "Choose a compression method supported by the archive format.";
        return;
      }
      const settings = { compression, archiveFormat, parallel, originalAction, conflictAction, relatedFiles: relatedEnabled, archiveDestination, compressionOptions: effectiveCompressionOptions(compression, compressionSettings, archiveFormat), ...(originalAction === "Move to subfolder" ? { originalsSubfolder } : {}) };
      const queued = new Set(queue.map((item) => item.path));
      const requested = new Set(requestedPaths);
      const skipped = paths.filter((path) => requested.has(path) && queued.has(path));
      const added = paths.filter((path) => requested.has(path) && !queued.has(path)).map((path) => ({ id: crypto.randomUUID(), path, settings: { ...settings, compressionOptions: { ...settings.compressionOptions } } }));
      if (!added.length || updateQueue([...queue, ...added])) {
        if (!updateInputs(paths.filter((path) => !requested.has(path)))) {
          operationError = "Items reached the queue, but could not be removed from Files. Both lists were retained.";
          separateGroupsAcrossPanels();
        } else {
          separateGroupsAcrossPanels();
          if (skipped.length) duplicates = skipped.map((path) => ({ path, reason: "Already in Queue" }));
        }
      }
    } catch { operationError = "Could not add the selected items to the queue."; }
  }

  function setQueueSelected(id: string, checked: boolean) {
    selectedQueueIds = checked ? [...selectedQueueIds, id] : selectedQueueIds.filter((item) => item !== id);
  }

  function selectQueueFromClick(id: string, checked: boolean, shift: boolean) {
    if (!queueSelectionMode) return;
    if (shift) {
      const visible = queueSections.flatMap((section) => section.group && collapsedGroups.includes(section.group.id) ? [] : section.paths.flatMap((path) => { const item = queueByPath.get(path); return item ? [item.id] : []; }));
      selectedQueueIds = applyRangeSelection(visible, selectedQueueIds, queueSelectionAnchor, id, checked);
      if (!queueSelectionAnchor || !visible.includes(queueSelectionAnchor)) queueSelectionAnchor = id;
    } else { setQueueSelected(id, checked); queueSelectionAnchor = id; }
  }

  function queueTooltip(item: QueueItem): string {
    return item.path + "\n\n" + queueTooltipFields(item).map((field) => `${field.label}: ${field.value}`).join("\n");
  }

  function queueTooltipFields(item: QueueItem) {
    const options = item.settings.compressionOptions;
    const destination = item.settings.archiveDestination;
    const format = item.settings.archiveFormat ?? "7z";
    return [
      { label: "Compression", value: item.settings.compression === "Max" ? "Maximum" : item.settings.compression, tone: "accent" },
      { label: "Archive format", value: `.${format}` },
      ...(options ? [
        { label: "Method", value: resolvedMethod(format, item.settings.compression, options.method) },
        ...(((options.method === "Automatic" && format === "7z") || ["LZMA", "LZMA2"].includes(options.method)) && item.settings.compression !== "Store" ? [
          { label: "Dictionary size", value: options.dictionarySize },
          { label: "Word size", value: options.wordSize },
        ] : []),
        ...(options.method === "PPMd" ? [
          { label: "PPMd memory", value: options.ppmdMemory },
          { label: "PPMd order", value: options.ppmdOrder },
        ] : []),
        ...(format === "7z" && item.settings.compression !== "Store" ? [{ label: "Solid mode", value: options.solidMode }] : []),
        { label: "Threads per job", value: options.threads },
      ] : []),
      { label: "Parallel jobs", value: String(item.settings.parallel) },
      { label: "Archive destination", value: !destination || destination.mode === "source" ? "Same folder as source" : destination.mode === "subfolder" ? `Subfolder: ${destination.path}` : destination.path },
      { label: "Originals after verification", value: item.settings.originalAction === "Move to _UNCOMPRESSED" ? "Move to subfolder" : item.settings.originalAction, tone: item.settings.originalAction === "Keep originals" ? "success" : "warning" },
      ...(item.settings.originalAction === "Move to subfolder" || item.settings.originalAction === "Move to _UNCOMPRESSED" ? [
        { label: "Originals subfolder", value: item.settings.originalsSubfolder ?? "_UNCOMPRESSED" },
      ] : []),
      { label: "Archive conflict", value: item.settings.conflictAction },
      { label: "Related files", value: item.settings.relatedFiles ? "On" : "Off", tone: item.settings.relatedFiles ? "accent" : "muted" },
    ];
  }

  function moveQueueToFiles() {
    requestMove("files", selectedQueueIds);
  }

  function moveQueueItemsToFiles(ids: string[]): boolean {
    if (queueLocked) { operationError = "Wait for the queue operation to finish before moving queue items."; return false; }
    if (!inputStorageReady || !queueStorageReady || !ids.length) return false;
    const movingIds = new Set(ids);
    const moving = queue.filter((item) => movingIds.has(item.id));
    const existing = new Set(paths);
    const skipped = moving.filter((item) => existing.has(item.path)).map((item) => ({ path: item.path, reason: "Already in Files" }));
    const nextPaths = [...new Set([...paths, ...moving.map((item) => item.path)])];
    if (!updateInputs(nextPaths)) return false;
    if (!updateQueue(queue.filter((item) => !movingIds.has(item.id)))) {
      operationError = "Items were copied to Files, but the queue could not be updated.";
      separateGroupsAcrossPanels();
      return false;
    }
    separateGroupsAcrossPanels();
    if (skipped.length) duplicates = skipped;
    return true;
  }

  function scheduleTabMeasurement() {
    if (tabMeasureFrame) cancelAnimationFrame(tabMeasureFrame);
    tabMeasureFrame = requestAnimationFrame(() => {
      tabMeasureFrame = 0;
      const selected = settingsTab === "settings" ? settingsTrigger : relatedTrigger;
      if (!selected || !selected.offsetWidth) return;
      tabIndicatorLeft = selected.offsetLeft;
      tabIndicatorWidth = selected.offsetWidth;
      tabIndicatorReady = true;
    });
  }

  $effect(() => {
    settingsTab;
    relatedEnabled;
    settingsTrigger;
    relatedTrigger;
    scheduleTabMeasurement();
    return () => { if (tabMeasureFrame) cancelAnimationFrame(tabMeasureFrame); tabMeasureFrame = 0; };
  });

  onMount(() => {
    const observer = new ResizeObserver(scheduleTabMeasurement);
    if (settingsTrigger) observer.observe(settingsTrigger);
    if (relatedTrigger) observer.observe(relatedTrigger);
    return () => observer.disconnect();
  });

  function persistWidths(left: number, right: number) {
    try { savePanelWidths(localStorage, { left, right }); widthError = ""; }
    catch { widthError = "Could not save panel widths."; }
  }

  function receiveRun(next: RunSnapshot | null) {
    if (next && newerRun(run, next)) run = next;
    runReady = true;
    if (runError.startsWith("Could not connect to queue updates:") || runError.startsWith("Could not read native queue state:")) runError = "";
    if (runIsBusy(run)) queueSelectionMode = false;
  }
  export function canReplaceWorkspace(): boolean {
    return runReady && !processing && !runCommandBusy && !startConfirmOpen && !cleanupConfirmOpen && !sourceReviewOpen && !recoveryOpen &&
      !processingDrops && activeDrop === null && incomingDrops.length === 0 && !folderScanning && !folderChoiceOpen &&
      !clearQueueOpen && !queueRemovalOpen && !moveConfirmOpen && !inputRemovalOpen &&
      !internalGroupMoveOpen && !groupCreateConflictOpen && !duplicateDialogOpen;
  }
  function nativeError(error: unknown): string {
    return typeof error === "string" ? error : error instanceof Error ? error.message : "The native operation failed.";
  }
  function groupDestinationName(destination: DropDestination): string {
    return destination.kind === "group" ? groups.find((group) => group.id === destination.groupId)?.name ?? "this group" : "this group";
  }
  async function refreshRun() {
    try { receiveRun(await getQueueRun()); runError = ""; }
    catch (error) { runReady = false; runError = `Could not read native queue state: ${nativeError(error)}`; }
  }
  onMount(() => {
    const dispose = observeQueueRun(receiveRun, (error) => { runReady = false; runError = `Could not connect to queue updates: ${nativeError(error)}`; });
    const timer = setInterval(() => { runNow = Date.now(); }, 1000);
    return () => { dispose(); clearInterval(timer); };
  });
  function requestStartQueue() {
    if (queueLocked || !queue.length || !queueStorageReady || !inputStorageReady) return;
    if (typeof parallel !== "number" || !Number.isInteger(parallel) || parallel < 1 || parallel > 6) { runError = "Parallel jobs must be a whole number between 1 and 6."; return; }
    startItems = structuredClone($state.snapshot(queue));
    startParallel = parallel;
    runError = "";
    startConfirmOpen = true;
  }
  async function confirmStartQueue() {
    if (runCommandBusy || processing) return;
    runCommandBusy = true;
    try {
      receiveRun(await startQueue(startItems, startParallel));
      startConfirmOpen = false;
      runError = "";
    } catch (error) {
      const message = `Could not confirm queue start: ${nativeError(error)}`;
      await refreshRun();
      if (processing) startConfirmOpen = false;
      runError = message;
    } finally { runCommandBusy = false; }
  }
  async function requestStopQueue() {
    if (!processing || runCommandBusy) return;
    runCommandBusy = true;
    try { receiveRun(await stopQueue()); runError = ""; }
    catch (error) { const message = `Could not confirm cancellation: ${nativeError(error)}`; await refreshRun(); runError = message; }
    finally { runCommandBusy = false; }
  }
  async function confirmCleanup() {
    if (!run || !cleanupAllowed || queueLocked || cleanupAction !== "recycle") return;
    const runId = run.runId;
    runCommandBusy = true;
    try { receiveRun(await cleanupOriginals(runId, "recycle", queue.map(({ id, path }) => ({ id, path })))); cleanupConfirmOpen = false; runError = ""; }
    catch (error) { const message = `Could not confirm original cleanup: ${nativeError(error)}`; await refreshRun(); runError = message; }
    finally { runCommandBusy = false; }
  }
  async function requestSourceReview() {
    if (!run || !sourceReviewAllowed || sourceReviewBusy || runCommandBusy) return;
    const runId = run.runId;
    const scope = queue.map(({ id, path }) => ({ id, path }));
    sourceReviewOpen = true;
    sourceReviewBusy = true;
    sourceReviewError = "";
    sourceReview = null;
    try {
      const report = await reviewOriginals(runId, scope);
      if (run?.runId === report.runId && queueMatchesRun(run, queue)) sourceReview = report;
      else sourceReviewError = "The displayed queue changed during source review. Compare the current verified run again.";
    } catch (error) { sourceReviewError = `Could not compare sources: ${nativeError(error)}`; }
    finally { sourceReviewBusy = false; }
  }
</script>

{#snippet fileDropZone(compact: boolean)}
  <div class="drop-zone" class:drop-compact={compact} class:drop-active={dropActive} bind:this={dropZone}>
    {#if !compact}<div class="drop-icon" aria-hidden="true"><FolderDown size="1.25em" /></div>{/if}
    <strong>{compact ? "Drop more files or folders" : "Drop files or folders here"}</strong>
    {#if !compact}<span>Drop files or folders from Explorer</span>{/if}
  </div>
{/snippet}

<div class="workspace">
  <nav class="compact-nav compact-nav-medium" aria-label="Side panels">
    <button type="button" aria-controls="files-panel" aria-pressed={compactSide === "files"} onclick={() => { compactSide = "files"; }}>Files</button>
    <button type="button" aria-controls="queue-panel" aria-pressed={compactSide === "queue"} onclick={() => { compactSide = "queue"; }}>Queue <span>{queue.length}</span></button>
  </nav>
  <nav class="compact-nav compact-nav-small" aria-label="Panels">
    <button type="button" aria-controls="files-panel" aria-pressed={compactView === "files"} onclick={() => { compactView = "files"; compactSide = "files"; }}>Files</button>
    <button type="button" aria-controls="settings-panel" aria-pressed={compactView === "settings"} onclick={() => { compactView = "settings"; }}>Settings</button>
    <button type="button" aria-controls="queue-panel" aria-pressed={compactView === "queue"} onclick={() => { compactView = "queue"; compactSide = "queue"; }}>Queue <span>{queue.length}</span></button>
  </nav>
  <div class="panels-viewport">
    <ScrollArea class="workspace-scroll" orientation="horizontal" label="Workspace panels">
    <div class="panels" data-side={compactSide} data-view={compactView} style:--left-width={`${leftWidth}px`} style:--right-width={`${rightWidth}px`}>
      <DragDropProvider sensors={dragSensors} onDragStart={onInternalDragStart} onDragMove={onInternalDragMove} onDragEnd={onInternalDragEnd}>
      <section class="panel" id="files-panel" aria-labelledby="files-title" bind:this={filesPanel}>
        <div class="panel-heading"><h2 id="files-title">Files</h2>{#if paths.length}<span class="count">{selectedPaths.length} / {paths.length} selected</span>{/if}</div>
        {#if paths.length}
        <div class="file-toolbar-group">
        <Toolbar.Root class="file-toolbar files-action-toolbar" aria-label="File selection actions">
          <Toolbar.Button class="toolbar-action" aria-label="Select all files" data-info-tooltip="Select all files" disabled={selectedPaths.length === paths.length} onclick={() => { selectedPaths = [...paths]; }}><CheckCheck size="1.25em" aria-hidden="true" /><span class="toolbar-label">Select all</span></Toolbar.Button>
          <Toolbar.Button class="toolbar-action" aria-label="Deselect all files" data-info-tooltip="Deselect all files" disabled={!selectedPaths.length} onclick={() => { selectedPaths = []; }}><CircleX size="1.25em" aria-hidden="true" /><span class="toolbar-label">Deselect all</span></Toolbar.Button>
          <Toolbar.Separator orientation="vertical" decorative class="toolbar-separator" />
          <Toolbar.Button class="toolbar-action" aria-label="Invert file selection" data-info-tooltip="Invert file selection" disabled={!paths.length} onclick={() => { selectedPaths = paths.filter((path) => !selectedPathSet.has(path)); }}><ArrowLeftRight size="1.25em" aria-hidden="true" /><span class="toolbar-label">Invert</span></Toolbar.Button>
          <Toolbar.Button class="toolbar-action" aria-label="Group selected files" data-info-tooltip="Group selected files" disabled={!selectedPaths.length || !groupStorageReady} onclick={() => requestCreateGroup("files")}><FolderPlus size="1.25em" aria-hidden="true" /><span class="toolbar-label">Group</span></Toolbar.Button>
        </Toolbar.Root>
        <Toolbar.Root class="file-toolbar files-action-toolbar" aria-label="File removal actions">
          <Toolbar.Button class="toolbar-action toolbar-danger" aria-label="Remove selected from the file list" data-info-tooltip="Remove selected files from the list" disabled={!selectedPaths.length || !inputStorageReady} onclick={() => requestInputRemoval("selected")}><ListMinus size="1.25em" aria-hidden="true" /><span class="toolbar-label">Remove</span></Toolbar.Button>
          <Toolbar.Button class="toolbar-action toolbar-danger" aria-label="Clear inputs" data-info-tooltip="Clear the file list" disabled={!paths.length || !inputStorageReady} onclick={clearInputs}><ListX size="1.25em" aria-hidden="true" /><span class="toolbar-label">Clear</span></Toolbar.Button>
        </Toolbar.Root>
        </div>
        {/if}
        <div class="panel-scroll files-scroll" class:has-files={paths.length > 0} style:--file-list-height={`${fileListHeight}px`}>
          {#if duplicates.length}<DuplicateNotice items={duplicates} bind:open={duplicateDialogOpen} onDismiss={() => { duplicateDialogOpen = false; duplicates = []; }} />{/if}
          <ScrollArea label="Files panel" bind:viewportRef={fileViewport}>
            <div class="panel-content">
              {#if !paths.length}{@render fileDropZone(false)}{/if}
              {#if paths.length}
                <div class="grouped-list" bind:this={inputList}>
                  {#each fileSections as section (section.group ? `group:${section.group.id}` : `path:${section.paths[0]}`)}
                  <div class:group-wrapper={!!section.group} class:group-drop-target={!!section.group && dropTarget?.kind === "group" && dropTarget.groupId === section.group.id} data-file-section data-first-path={section.paths[0]} data-group-id={section.group?.id}>
                  {#if section.group}
                    <GroupHeader name={section.group.name} itemCount={section.paths.length} selectedCount={section.paths.filter((path) => selectedPathSet.has(path)).length} onRename={(name) => section.group ? renameGroup(section.group.id, name) : false} expanded={!collapsedGroups.includes(section.group.id)} onToggleExpanded={() => { if (section.group) toggleGroupExpanded(section.group.id); }} disabled={!groupStorageReady || !inputStorageReady || !queueStorageReady} moveLabel="Move group to Queue" onSelectAll={() => selectGroup("files", section.paths, true)} onDeselectAll={() => selectGroup("files", section.paths, false)} onMove={() => requestMove("queue", section.paths)} onRemove={() => requestGroupRemoval("files", section.paths, true)} onClear={() => requestGroupRemoval("files", section.paths, false)} onUngroup={() => { if (section.group) ungroup(section.group, section.paths); }} />
                  {/if}
                  {#if !section.group || !collapsedGroups.includes(section.group.id)}
                  <ul class="input-list">
                  {#each section.paths as path (path)}
                    {@const displayPath = formatPath(path, pathTextWidth, pathFont)}
                    <li class:checked={selectedPathSet.has(path)}>
                      <FileDragHandle {path} disabled={!inputStorageReady || !queueStorageReady || !groupStorageReady} />
                      <label data-info-tooltip={displayPath.truncated ? path : undefined} data-info-placement="right">
                        <input type="checkbox" aria-label={path} checked={selectedPathSet.has(path)} onclick={(event) => selectFileFromClick(path, event.currentTarget.checked, event.shiftKey)} />
                        <span class="input-path" aria-hidden="true"><span class="input-path-content"><span class="path-directory">{displayPath.directory}</span><span class="path-filename">{displayPath.filename}</span></span></span>
                      </label>
                      <button type="button" class="file-move" aria-label={`Move ${path} to queue`} data-info-tooltip="Move to queue" data-info-placement="right" disabled={!inputStorageReady || !queueStorageReady} onclick={() => requestMove("queue", [path])}><ArrowRight size="1.333rem" aria-hidden="true" /></button>
                    </li>
                  {/each}
                  </ul>
                  {/if}
                  </div>
                  {/each}
                </div>
              {/if}
            </div>
          </ScrollArea>
        </div>
        {#if paths.length}<div class="compact-drop">{@render fileDropZone(true)}</div>{/if}
        {#if paths.length}<div class="panel-footer file-footer">
          <Button variant="primary" disabled={!selectedPaths.length || !inputStorageReady || !queueStorageReady} onclick={addToQueue}><ListPlus size="1.25em" aria-hidden="true" />Move to queue ({selectedPaths.length}/{paths.length})</Button>
        </div>{/if}
      </section>
      </DragDropProvider>

      <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
      <div class="panel-divider" role="separator" tabindex="0" aria-label="Resize files panel" aria-orientation="vertical" aria-controls="files-panel" aria-valuemin={minPanelWidth} aria-valuemax={maxPanelWidth} aria-valuenow={leftWidth} use:panelResize={{ value: leftWidth, min: minPanelWidth, max: maxPanelWidth, direction: 1, onChange: (value) => { leftWidth = value; }, onCommit: (value) => persistWidths(value, rightWidth) }}></div>

      <section class="panel settings-panel" id="settings-panel" aria-label="Settings">
        <Tabs.Root bind:value={settingsTab} class="settings-tabs">
          <div class="panel-heading">
            <Tabs.List aria-label="Settings sections" class="settings-tab-list">
              <span class="tab-indicator" class:ready={tabIndicatorReady} style:left={`${tabIndicatorLeft}px`} style:width={`${tabIndicatorWidth}px`} aria-hidden="true"></span>
              <Tabs.Trigger value="settings" bind:ref={settingsTrigger}>Settings</Tabs.Trigger>
              <Tabs.Trigger value="related" bind:ref={relatedTrigger}>Related files <span class:enabled={relatedEnabled} class="tab-state">{relatedEnabled ? "On" : "Off"}</span></Tabs.Trigger>
            </Tabs.List>
          </div>
          <div class="panel-scroll">
          <ScrollArea label="Settings content">
            <div class="panel-content settings-content">
              <div class="settings-reset-all"><Button disabled={tabSettingsAreDefault} onclick={resetCurrentTabSettings}><Undo2 size="1.25em" aria-hidden="true" />Reset all settings</Button></div>
              <Tabs.Content value="settings" class="settings-tab-content" tabindex={-1}>
              <SettingGroup title="Compression" onReset={resetCompression} isDefault={compressionIsDefault}>
                <SettingRow label="Archive format" info="Choose the archive file extension. Available compression methods depend on the format." onReset={() => { archiveFormat = "7z"; }} isDefault={archiveFormat === "7z"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={formatOptions} bind:value={archiveFormat} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                <SettingRow label="Compression level" onReset={() => { compression = "Normal"; }} isDefault={compression === "Normal"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={compressionOptions} bind:value={compression} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                <SettingRow label="Compression method" onReset={() => { compressionSettings.method = "Automatic"; }} isDefault={compressionSettings.method === "Automatic"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={methodOptions} bind:value={compressionSettings.method} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                {#if isLzmaMethod}
                  <SettingRow label="Dictionary size" info="Larger dictionaries can improve compression but use more memory." onReset={() => { compressionSettings.dictionarySize = "Automatic"; }} isDefault={compressionSettings.dictionarySize === "Automatic"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Select options={dictionaryOptions} bind:value={compressionSettings.dictionarySize} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                    {/snippet}
                  </SettingRow>
                  <SettingRow label="Word size" info="Larger values can improve compression but may take longer." onReset={() => { compressionSettings.wordSize = "Automatic"; }} isDefault={compressionSettings.wordSize === "Automatic"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Select options={wordOptions} bind:value={compressionSettings.wordSize} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                    {/snippet}
                  </SettingRow>
                {:else if compressionSettings.method === "PPMd"}
                  <SettingRow label="PPMd memory" info="PPMd uses this amount of memory for both compression and extraction." onReset={() => { compressionSettings.ppmdMemory = "Automatic"; }} isDefault={compressionSettings.ppmdMemory === "Automatic"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Select options={memoryOptions} bind:value={compressionSettings.ppmdMemory} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                    {/snippet}
                  </SettingRow>
                  <SettingRow label="PPMd order" onReset={() => { compressionSettings.ppmdOrder = "Automatic"; }} isDefault={compressionSettings.ppmdOrder === "Automatic"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Select options={orderOptions} bind:value={compressionSettings.ppmdOrder} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                    {/snippet}
                  </SettingRow>
                {/if}
                {#if archiveFormat === "7z"}
                <SettingRow label="Solid mode" info="Solid archives compress files together and can make extracting one file slower." onReset={() => { compressionSettings.solidMode = "Automatic"; }} isDefault={compressionSettings.solidMode === "Automatic"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={solidOptions} bind:value={compressionSettings.solidMode} disabled={compression === "Store"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                {/if}
              </SettingGroup>
              <SettingGroup title="Queue processing" onReset={resetProcessing} isDefault={processingIsDefault}>
                <SettingRow label="Parallel jobs" info="The maximum number of archive jobs running at once." onReset={() => { parallel = 6; }} isDefault={parallel === 6}>
                  {#snippet control({ labelId, descriptionId })}
                    <input class="parallel-input" type="number" min="1" max="6" bind:value={parallel} aria-labelledby={labelId} aria-describedby={descriptionId} />
                  {/snippet}
                </SettingRow>
                <SettingRow label="Threads per job" info="Limits threads per archive. Multiple jobs can increase total CPU and memory use." onReset={() => { compressionSettings.threads = "Automatic"; }} isDefault={compressionSettings.threads === "Automatic"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={threadOptions} bind:value={compressionSettings.threads} disabled={compression === "Store" || compressionSettings.method === "PPMd"} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
              </SettingGroup>
              <SettingGroup title="Archives" onReset={resetArchives} isDefault={archivesAreDefault}>
                <SettingRow label="Archive destination" onReset={() => { archiveDestinationMode = "subfolder"; }} isDefault={archiveDestinationMode === "subfolder"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={destinationOptions} bind:value={archiveDestinationMode} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                {#if archiveDestinationMode === "subfolder"}
                  <SettingRow label="Archive subfolder" onReset={() => { archiveSubfolder = "_ZIPBC_Archives"; }} isDefault={archiveSubfolder === "_ZIPBC_Archives"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Input bind:value={archiveSubfolder} aria-labelledby={labelId} aria-describedby={descriptionId} aria-invalid={!validSubfolderName(archiveSubfolder)} />
                    {/snippet}
                  </SettingRow>
                {:else if archiveDestinationMode === "custom"}
                  <SettingRow label="Destination folder" onReset={() => { customArchiveFolder = ""; }} isDefault={customArchiveFolder === ""}>
                    {#snippet control({ labelId, descriptionId })}
                      <Input bind:value={customArchiveFolder} placeholder="Full folder path" aria-labelledby={labelId} aria-describedby={descriptionId} aria-invalid={!validAbsoluteFolder(customArchiveFolder)} />
                    {/snippet}
                  </SettingRow>
                {/if}
                <SettingRow label="Archive conflict" onReset={() => { conflictAction = "Rename new"; }} isDefault={conflictAction === "Rename new"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={conflictOptions} bind:value={conflictAction} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
              </SettingGroup>
              <SettingGroup title="Original files" onReset={resetOriginals} isDefault={originalsAreDefault}>
                <SettingRow label="Originals after verification" info="Original actions begin after archive verification and final source checks. Recycle Bin handles verified files individually, including folder contents and companion files; folder shells and changed or new files remain. Durable staging records support recovery. The batch confirmation explains Shell handoff and cloud-sync risks." onReset={() => { originalAction = "Move to subfolder"; }} isDefault={originalAction === "Move to subfolder"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={originalOptions} bind:value={originalAction} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
                {#if originalAction === "Move to subfolder"}
                  <SettingRow label="Subfolder name" onReset={() => { originalsSubfolder = "_ZIPBC_Originals"; }} isDefault={originalsSubfolder === "_ZIPBC_Originals"}>
                    {#snippet control({ labelId, descriptionId })}
                      <Input bind:value={originalsSubfolder} aria-labelledby={labelId} aria-describedby={descriptionId} aria-invalid={!validSubfolderName(originalsSubfolder)} />
                    {/snippet}
                  </SettingRow>
                {/if}
              </SettingGroup>
              <SettingGroup title="Confirmations" onReset={() => { confirmMoves = true; }} isDefault={confirmMoves}>
                <SettingRow label="Confirm moves between panels" onReset={() => { confirmMoves = true; }} isDefault={confirmMoves}>
                  {#snippet control({ labelId, descriptionId })}
                    <Switch bind:checked={confirmMoves} aria-labelledby={labelId} aria-describedby={descriptionId} />
                  {/snippet}
                </SettingRow>
              </SettingGroup>
              <SettingGroup title="Folder drops" onReset={() => { folderDropPreference = "ask"; }} isDefault={folderDropPreference === "ask"}>
                <SettingRow label="When dropping folders" onReset={() => { folderDropPreference = "ask"; }} isDefault={folderDropPreference === "ask"}>
                  {#snippet control({ labelId, descriptionId })}
                    <Select options={folderDropOptions} bind:value={folderDropPreference} triggerProps={{ "aria-labelledby": labelId, "aria-describedby": descriptionId }} />
                  {/snippet}
                </SettingRow>
              </SettingGroup>
              <div class="settings-snapshot"><span>Settings apply when added to queue</span><InfoTooltip label="About queued settings" text="Each item retains its queued settings. Parallel jobs applies to the entire queue when Start is confirmed. Groups organize the list; each queued item creates its own archive." /></div>
              </Tabs.Content>
              <Tabs.Content value="related" class="settings-tab-content" tabindex={-1}>
                <GroupingPreview bind:enabled={relatedEnabled} />
              </Tabs.Content>
              <div class="preview-hint"><span>Verified batch compression</span><InfoTooltip label="About queue processing" text="All items must verify before any original action begins. A failure or cancellation before cleanup retains every original. Once cleanup begins, review each original-file outcome. Restoring a saved queue does not restore verification results." /></div>
            </div>
          </ScrollArea>
          </div>
        </Tabs.Root>
      </section>

      <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
      <div class="panel-divider" role="separator" tabindex="0" aria-label="Resize queue panel" aria-orientation="vertical" aria-controls="queue-panel" aria-valuemin={minPanelWidth} aria-valuemax={maxPanelWidth} aria-valuenow={rightWidth} use:panelResize={{ value: rightWidth, min: minPanelWidth, max: maxPanelWidth, direction: -1, onChange: (value) => { rightWidth = value; }, onCommit: (value) => persistWidths(leftWidth, value) }}></div>

      <section class="panel" id="queue-panel" aria-labelledby="queue-title">
        <div class="panel-heading">
          <h2 id="queue-title">Queue</h2>
          <div class="queue-heading-actions">
            <span class="count">{#if queueSelectionMode}{selectedQueueIds.length} / {queue.length} selected{:else}{queue.length} items{/if}</span>
            <div class="bulk-edit-toggle">
              <label for="queue-bulk-edit">Bulk edit</label>
              <Switch id="queue-bulk-edit" bind:checked={queueSelectionMode} disabled={(queueLocked && !queueSelectionMode) || (!queue.length && !queueSelectionMode)} />
            </div>
          </div>
        </div>
        {#if queue.length}
          <div class="file-toolbar-group">
          {#if queueSelectionMode}
          <Toolbar.Root class="file-toolbar files-action-toolbar" aria-label="Queue selection actions">
            <Toolbar.Button class="toolbar-action" aria-label="Select all queued items" data-info-tooltip="Select all queued items" disabled={selectedQueueIds.length === queue.length} onclick={() => { selectedQueueIds = queue.map((item) => item.id); }}><CheckCheck size="1.25em" aria-hidden="true" /><span class="toolbar-label">Select all</span></Toolbar.Button>
            <Toolbar.Button class="toolbar-action" aria-label="Deselect all queued items" data-info-tooltip="Deselect all queued items" disabled={!selectedQueueIds.length} onclick={() => { selectedQueueIds = []; }}><CircleX size="1.25em" aria-hidden="true" /><span class="toolbar-label">Deselect all</span></Toolbar.Button>
            <Toolbar.Separator orientation="vertical" decorative class="toolbar-separator" />
            <Toolbar.Button class="toolbar-action" aria-label="Invert queue selection" data-info-tooltip="Invert queue selection" onclick={() => { selectedQueueIds = queue.filter((item) => !selectedQueueIdSet.has(item.id)).map((item) => item.id); }}><ArrowLeftRight size="1.25em" aria-hidden="true" /><span class="toolbar-label">Invert</span></Toolbar.Button>
            <Toolbar.Button class="toolbar-action" aria-label="Group selected queue items" data-info-tooltip="Group selected queue items" disabled={!selectedQueueIds.length || !groupStorageReady} onclick={() => requestCreateGroup("queue")}><FolderPlus size="1.25em" aria-hidden="true" /><span class="toolbar-label">Group</span></Toolbar.Button>
          </Toolbar.Root>
          {/if}
          <Toolbar.Root class={queueSelectionMode ? "file-toolbar files-action-toolbar" : "file-toolbar files-action-toolbar queue-clear-only"} aria-label="Queue removal actions">
            {#if queueSelectionMode}
            <Toolbar.Button class="toolbar-action toolbar-danger" aria-label="Remove selected items from queue" data-info-tooltip="Remove selected items from queue" disabled={!selectedQueueIds.length || !queueStorageReady} onclick={requestQueueRemoval}><ListMinus size="1.25em" aria-hidden="true" /><span class="toolbar-label">Remove</span></Toolbar.Button>
            {/if}
            <Toolbar.Button bind:ref={clearQueueButton} class="toolbar-action toolbar-danger" aria-label="Clear queue" data-info-tooltip="Clear queue" disabled={!queueStorageReady || queueLocked} onclick={() => { clearQueueError = ""; clearQueueOpen = true; }}><ListX size="1.25em" aria-hidden="true" /><span class="toolbar-label">Clear queue</span></Toolbar.Button>
          </Toolbar.Root>
          </div>
        {/if}
        <div class="panel-scroll">
          <ScrollArea label="Queue panel">
            <div class="panel-content">
              <div class="queue-list" aria-label="Queue items">
                {#if queue.length}
                  <div class="grouped-list" bind:this={queueList}>
                    {#each queueSections as section (section.group ? `group:${section.group.id}` : `path:${section.paths[0]}`)}
                    <div class:group-wrapper={!!section.group}>
                    {#if section.group}
                      <GroupHeader name={section.group.name} itemCount={section.paths.length} selectedCount={section.paths.filter((path) => { const item = queueByPath.get(path); return !!item && selectedQueueIdSet.has(item.id); }).length} onRename={(name) => section.group ? renameGroup(section.group.id, name) : false} expanded={!collapsedGroups.includes(section.group.id)} onToggleExpanded={() => { if (section.group) toggleGroupExpanded(section.group.id); }} selectionEnabled={queueSelectionMode} disabled={!groupStorageReady || !inputStorageReady || !queueStorageReady} moveLabel="Move group to Files" onSelectAll={() => selectGroup("queue", section.paths, true)} onDeselectAll={() => selectGroup("queue", section.paths, false)} onMove={() => requestMove("files", section.paths.flatMap((path) => { const item = queueByPath.get(path); return item ? [item.id] : []; }))} onRemove={() => requestGroupRemoval("queue", section.paths, true)} onClear={() => requestGroupRemoval("queue", section.paths, false)} onUngroup={() => { if (section.group) ungroup(section.group, section.paths); }} />
                    {/if}
                    {#if !section.group || !collapsedGroups.includes(section.group.id)}
                    <ul class="queue-items">
                    {#each section.paths as path (path)}
                      {@const item = queueByPath.get(path)}
                      {#if item}
                      {@const displayPath = formatPath(item.path, queuePathWidth, queuePathFont)}
                      <li class:bulk-selected={queueSelectionMode && selectedQueueIdSet.has(item.id)} class:bulk-unselected={queueSelectionMode && !selectedQueueIdSet.has(item.id)}>
                        <div class="queue-entry" class:queue-entry-readonly={!queueSelectionMode} data-queue-item>
                          {#if queueSelectionMode}<button type="button" class="queue-remove" aria-label={`Move ${item.path} back to Files`} data-info-tooltip="Move back to Files" data-info-placement="left" data-info-anchor-selector="[data-queue-item]" disabled={!inputStorageReady || !queueStorageReady} onclick={() => requestMove("files", [item.id])}>
                            <ArrowLeft size="1.333rem" aria-hidden="true" />
                          </button>{/if}
                          <label class="queue-select" class:selecting={queueSelectionMode} data-info-tooltip={item.path} data-info-details={JSON.stringify(queueTooltipFields(item))} data-info-placement="left" data-info-anchor-selector="[data-queue-item]">
                            <input type="checkbox" aria-label={`Select ${queueTooltip(item)}`} checked={selectedQueueIdSet.has(item.id)} disabled={!queueSelectionMode} onclick={(event) => selectQueueFromClick(item.id, event.currentTarget.checked, event.shiftKey)} />
                            <span class="input-path queue-path" aria-hidden="true"><span class="input-path-content"><span class="path-directory">{displayPath.directory}</span><span class="path-filename">{displayPath.filename}</span></span></span>
                            <span class="queue-meta">
                              {#if runResults.get(item.id)?.path === item.path}<span class="method-badge" title={runResults.get(item.id)?.message}>{runResults.get(item.id)?.state}</span>{/if}
                              <span class="compression-badge">{item.settings.compression === "Max" ? "Maximum" : item.settings.compression}</span>
                              <span class="method-badge">{resolvedMethod(item.settings.archiveFormat ?? "7z", item.settings.compression, item.settings.compressionOptions?.method ?? "Automatic")}</span>
                            </span>
                          </label>
                        </div>
                      </li>
                      {/if}
                    {/each}
                    </ul>
                    {/if}
                    </div>
                    {/each}
                  </div>
                {:else}<div class="queue-empty"><strong>Your queue is empty</strong></div>{/if}
              </div>
            </div>
          </ScrollArea>
        </div>
        {#if !queueSelectionMode}
        <div class="queue-fixed">
              <div class="actions"><Button disabled={!processing || runCommandBusy || run?.state === "cancelling" || run?.state === "cleaning"} onclick={() => void requestStopQueue()}><Square size="1.25em" aria-hidden="true" />{run?.state === "cancelling" ? "Stopping…" : "Stop queue"}</Button></div>
              <div class="card progress-card">
                <div class="list-heading"><h3>Overall progress</h3><span>{counts.progress}%</span></div>
                <Progress.Root value={counts.progress} aria-label="Overall progress" />
                <p>{run ? `${status.previousRun ? "Last run: " : ""}${status.state}. ${counts.completed} of ${status.runTotal} completed; ${counts.failed} failed.` : "Ready. Waiting for files."}{#if outcomeNotice} {outcomeNotice}{/if}</p>
                {#if Object.values(cleanupFileCounts).some((count) => count > 0)}<p>Files: {cleanupFileCounts.recycled} recycled; {cleanupFileCounts.retained} retained; {cleanupFileCounts.cleanupFailed} cleanup failed; {cleanupFileCounts.recoveryNeeded} need recovery.</p>{/if}
                <CleanupOutcomes {run} />
              </div>
              <div class="card activity">
                <div class="list-heading"><h3>Activity log</h3><span>{run?.logs.length ?? 0} entries</span></div>
                <div class="log" role="log" aria-label="Activity log">{run?.logs.join("\n") || "No activity yet."}</div>
              </div>
              <Button disabled={queueLocked || !cleanupAllowed} onclick={() => { cleanupAction = ""; cleanupConfirmOpen = true; }}>Clean up originals...</Button>
              <Button disabled={queueLocked || !sourceReviewAllowed} onclick={() => void requestSourceReview()}>Review retained originals...</Button>
              <RecoveryDialog disabled={processing || runCommandBusy || startConfirmOpen || cleanupConfirmOpen || sourceReviewOpen} refreshKey={processing ? "busy" : `${run?.runId ?? ""}:${run?.revision ?? 0}`} onopenchange={(open) => { recoveryOpen = open; }} />
        </div>
        <div class="panel-footer"><Button variant="primary" disabled={queueSelectionMode || queueLocked || !queue.length || !queueStorageReady || !inputStorageReady} onclick={requestStartQueue}><Play size="1.25em" aria-hidden="true" />Start queue</Button></div>
        {:else}
        <div class="panel-footer file-footer">
          <Button variant="primary" disabled={!selectedQueueIds.length || !inputStorageReady || !queueStorageReady} onclick={moveQueueToFiles}><ArrowLeft size="1.25em" aria-hidden="true" />Move back to Files ({selectedQueueIds.length}/{queue.length})</Button>
          <Button onclick={() => { queueSelectionMode = false; }}>Done bulk editing</Button>
        </div>
        {/if}
      </section>
    </div>
    </ScrollArea>
  </div>
  {#if dropTarget?.kind === "between"}<div class="drop-insertion-marker" aria-hidden="true" style:left={`${dropTarget.marker.left}px`} style:top={`${dropTarget.marker.top}px`} style:width={`${dropTarget.marker.width}px`}></div>{/if}
  {#if folderScanning}<div class="folder-scanning" role="status">Reading dropped items…</div>{/if}
  {#if pendingGroupCleanup.length}<div class="group-recovery" role="alert"><span>Group cleanup could not be saved.</span><Button onclick={() => forgetRemovedPaths(pendingGroupCleanup)}>Retry group cleanup</Button></div>{/if}
  {#if pendingGroupSeparation}<div class="group-recovery" role="alert"><span>Groups need to be updated before renaming.</span><Button onclick={separateGroupsAcrossPanels}>Retry organizing groups</Button></div>{/if}
  {#if runError}<div class="group-recovery" role="alert"><span>{runError}</span><Button disabled={runCommandBusy} onclick={() => void refreshRun()}>Refresh queue status</Button></div>{/if}
  <QueueStatusBar {...status} completed={counts.completed} created={counts.created} reused={counts.reused} failed={counts.failed} active={counts.active} maxActive={run?.parallel ?? 0} progress={counts.progress} {elapsed} error={!inputStorageReady ? "Could not restore selected files; their saved data was retained." : !queueStorageReady ? "Could not restore the queue; its saved data was retained." : runError || operationError || groupError || expansionError || dialogSessionError || sessionJournalError || foregroundError || settingsError || selectionError || widthError} />
</div>

<SourceReviewDialog bind:open={sourceReviewOpen} review={sourceReview} busy={sourceReviewBusy} error={sourceReviewError} onrefresh={() => void requestSourceReview()} />

<AlertDialog.Root open={startConfirmOpen} onOpenChange={(open) => { if (!runCommandBusy) startConfirmOpen = open; }}>
  <AlertDialog.Content>
    <AlertDialog.Title>Start this batch?</AlertDialog.Title>
    <AlertDialog.Description>Process all {startItems.length} queued items with {startParallel} parallel jobs. Each item uses its saved archive settings. Groups organize the list; they do not combine archives.</AlertDialog.Description>
    <p>Only after every archive passes entry and SHA-256 verification, apply these original actions:</p>
    <ul>{#each startActions as entry}<li>{entry.count} × {entry.action}</li>{/each}</ul>
    {#if startItems.some((item) => item.settings.originalAction === "Recycle Bin")}<p class="dialog-error">{recycleWarning}</p>
    {:else if startItems.some((item) => item.settings.originalAction !== "Keep originals")}<p>Moving originals in a cloud folder can sync changes to other devices.</p>{/if}
    <p>If compression or verification fails, is skipped, or is cancelled, original cleanup does not begin. Once cleanup begins, completed actions remain in effect; review each original-file outcome and the log.</p>
    {#if runError}<p class="dialog-error" role="alert">{runError}</p>{/if}
    <div class="ui-dialog-actions"><AlertDialog.Cancel disabled={runCommandBusy}>Cancel</AlertDialog.Cancel><Button variant="primary" disabled={runCommandBusy || processing || !runReady} onclick={() => void confirmStartQueue()}>{runCommandBusy ? "Starting…" : "Confirm and start"}</Button></div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={cleanupConfirmOpen} onOpenChange={(open) => { if (!runCommandBusy) cleanupConfirmOpen = open; }}>
  <AlertDialog.Content>
    <AlertDialog.Title>Clean up verified originals?</AlertDialog.Title>
    <AlertDialog.Description>Recheck the archives and {run?.cleanupCount ?? 0} retained originals from this completed batch before applying cleanup. Files that fail the recheck are retained.</AlertDialog.Description>
    <p>This cleanup applies to the completed batch below, including its matching companion files:</p>
    <ul class="cleanup-scope">{#each run?.items ?? [] as item (item.id)}<li>{item.path}</li>{/each}</ul>
    {#if !cleanupAllowed}<p class="dialog-error" role="alert">This queue no longer matches the completed batch. Cleanup is unavailable.</p>{/if}
    <Select options={[{ value: "recycle", label: "Recycle Bin" }, { value: "delete", label: "Permanently delete (unavailable)", disabled: true }]} bind:value={cleanupAction} label="Cleanup action" disabled={runCommandBusy} />
    {#if cleanupAction === "recycle"}<p class="dialog-error">{recycleWarning}</p>{/if}
    <p>Permanent deletion is unavailable.</p>
    {#if runError}<p class="dialog-error" role="alert">{runError}</p>{/if}
    <div class="ui-dialog-actions"><AlertDialog.Cancel disabled={runCommandBusy}>Close</AlertDialog.Cancel><Button variant="danger" disabled={runCommandBusy || !cleanupAllowed || queueLocked || cleanupAction !== "recycle"} onclick={() => void confirmCleanup()}>{runCommandBusy ? "Starting…" : "Confirm and recycle"}</Button></div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={clearQueueOpen}>
  <AlertDialog.Content onCloseAutoFocus={(event) => {
    if (clearQueueButton instanceof HTMLButtonElement && !clearQueueButton.disabled) { event.preventDefault(); clearQueueButton.focus(); }
  }}>
    <AlertDialog.Title>Clear queue?</AlertDialog.Title>
    <AlertDialog.Description>Move items back to Files, or remove them from the queue? Removing cannot be undone. Your files won't be deleted.</AlertDialog.Description>
    {#if clearQueueError}<p class="dialog-error" role="alert">{clearQueueError}</p>{/if}
    <div class="ui-dialog-actions">
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <Button disabled={!inputStorageReady} onclick={() => {
        if (moveQueueItemsToFiles(queue.map((item) => item.id))) clearQueueOpen = false;
        else clearQueueError = operationError || "Could not move items to Files.";
      }}>Move to Files</Button>
      <Button variant="danger" onclick={() => {
        const removedPaths = queue.map((item) => item.path);
        if (updateQueue([])) { clearQueueOpen = false; forgetRemovedPaths(removedPaths); }
        else clearQueueError = operationError || "Could not clear the queue.";
      }}>Remove from queue</Button>
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={folderChoiceOpen} onOpenChange={(open) => { if (!open) finishFolderChoice(null); }}>
  <AlertDialog.Content>
    <AlertDialog.Title>{showGroupConfirmation ? "Add to group?" : showFolderChoices && showLooseChoices ? "How should items be added?" : showFolderChoices ? "How should folders be added?" : "How should files be added?"}</AlertDialog.Title>
    <AlertDialog.Description>{showGroupConfirmation ? `Add the dropped items to ${destinationGroupName}?${showFolderChoices ? " Folder links are skipped." : ""}` : showFolderChoices ? "Folder links are skipped. Folder groups use the full folder path as their name." : "Choose how to add the dropped files."}</AlertDialog.Description>
    {#if showFolderChoices}
    {#if showLooseChoices}<h3 class="folder-choice-heading">Folders</h3>{/if}
    <RadioGroup bind:value={folderChoiceDraft} aria-label="How to add folders" class="folder-choice-options">
      <label class="folder-choice-option" class:selected={folderChoiceDraft === "folder"} for="folder-choice-folder">
        <RadioGroupItem id="folder-choice-folder" value="folder" />
        <span><strong>Add as folders</strong><small>Keep each folder as one item.</small></span>
      </label>
      <label class="folder-choice-option" class:selected={folderChoiceDraft === "contents"} for="folder-choice-contents">
        <RadioGroupItem id="folder-choice-contents" value="contents" />
        <span><strong>Add contents as groups</strong><small>Add immediate files and subfolders as separate items.</small></span>
      </label>
      <label class="folder-choice-option" class:selected={folderChoiceDraft === "recursive"} for="folder-choice-recursive">
        <RadioGroupItem id="folder-choice-recursive" value="recursive" />
        <span><strong>Add files recursively as groups</strong><small>Include files in subfolders.</small></span>
      </label>
    </RadioGroup>
    {/if}
    {#if showLooseChoices}
    {#if showFolderChoices}<h3 class="folder-choice-heading">Loose files</h3>{/if}
    <RadioGroup bind:value={looseChoiceDraft} aria-label="How to add loose files" class="folder-choice-options">
      <label class="folder-choice-option" class:selected={looseChoiceDraft === "separate"} for="loose-choice-separate">
        <RadioGroupItem id="loose-choice-separate" value="separate" />
        <span><strong>Add separately</strong><small>Keep each file as an individual item.</small></span>
      </label>
      <label class="folder-choice-option" class:selected={looseChoiceDraft === "group"} for="loose-choice-group">
        <RadioGroupItem id="loose-choice-group" value="group" />
        <span><strong>Add as a group</strong><small>Place the files together in a group.</small></span>
      </label>
    </RadioGroup>
    {/if}
    <div class="ui-dialog-actions"><AlertDialog.Cancel onclick={() => finishFolderChoice(null)}>Cancel</AlertDialog.Cancel><Button variant="primary" onclick={() => finishFolderChoice({ folder: folderChoiceDraft, loose: looseChoiceDraft })}>Add items</Button></div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={moveConfirmOpen}>
  <AlertDialog.Content>
    <AlertDialog.Title>{moveDirection === "queue" ? "Move to queue?" : "Move back to Files?"}</AlertDialog.Title>
    <AlertDialog.Description>Move {moveTargets.length} {moveTargets.length === 1 ? "item" : "items"} {moveDirection === "queue" ? "to the queue" : "back to Files"}?</AlertDialog.Description>
    <div class="move-confirm-option"><Checkbox id="skip-move-confirm" bind:checked={skipMovePrompt} /><label for="skip-move-confirm">Do not ask again</label></div>
    <div class="ui-dialog-actions">
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <Button variant="primary" onclick={confirmMove}>{moveDirection === "queue" ? "Move to queue" : "Move to Files"}</Button>
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={internalGroupMoveOpen}>
  <AlertDialog.Content>
    <AlertDialog.Title>Move to group?</AlertDialog.Title>
    <AlertDialog.Description>Move {internalGroupMoveTargets.length} {internalGroupMoveTargets.length === 1 ? "item" : "items"} to {groupDestinationName(internalGroupMoveDestination)}?</AlertDialog.Description>
    <div class="ui-dialog-actions"><AlertDialog.Cancel>Cancel</AlertDialog.Cancel><Button variant="primary" onclick={() => { internalGroupMoveOpen = false; moveFilesWithinPanel(internalGroupMoveTargets, internalGroupMoveDestination); }}>Move items</Button></div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={groupCreateConflictOpen}>
  <AlertDialog.Content>
    <AlertDialog.Title>Some items are already grouped</AlertDialog.Title>
    <AlertDialog.Description>Combine the affected groups and selected items, or group only the selected loose items?</AlertDialog.Description>
    {#if groupCreateError}<p class="dialog-error" role="alert">{groupCreateError}</p>{/if}
    <div class="ui-dialog-actions">
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <Button disabled={!groupConflictPaths("loose").length} onclick={() => resolveGroupCreate("loose")}>Only loose items</Button>
      <Button variant="primary" onclick={() => resolveGroupCreate("combine")}>Combine groups</Button>
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={queueRemovalOpen}>
  <AlertDialog.Content>
    <AlertDialog.Title>{queueRemovalAllGroup ? "Remove group items?" : "Remove selected items?"}</AlertDialog.Title>
    <AlertDialog.Description>Remove {queueRemovalTargets.length} {queueRemovalTargets.length === 1 ? "item" : "items"} from the queue? This cannot be undone. Your files won't be deleted.</AlertDialog.Description>
    {#if queueRemovalError}<p class="dialog-error" role="alert">{queueRemovalError}</p>{/if}
    <div class="ui-dialog-actions">
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <Button variant="danger" onclick={confirmQueueRemoval}>Remove from queue</Button>
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={inputRemovalOpen}>
  <AlertDialog.Content>
    <AlertDialog.Title>{inputRemovalMode === "all" ? "Clear file list?" : inputRemovalMode === "group" ? "Remove group items?" : "Remove selected items?"}</AlertDialog.Title>
    <AlertDialog.Description>Remove {inputRemovalTargets.length} {inputRemovalTargets.length === 1 ? "item" : "items"} from the list? Your files won't be deleted.</AlertDialog.Description>
    {#if inputRemovalError}<p class="dialog-error" role="alert">{inputRemovalError}</p>{/if}
    <div class="ui-dialog-actions">
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <Button variant="danger" onclick={confirmInputRemoval}>Remove from list</Button>
    </div>
  </AlertDialog.Content>
</AlertDialog.Root>

<style>
  .workspace { --border: var(--workspace-border); box-sizing: border-box; display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .compact-nav { display: none; flex: none; gap: 0.5rem; padding: 0.5rem 1rem; border-bottom: 1px solid var(--border); }
  .compact-nav button { min-height: 2.5rem; padding: 0.333rem 0.833rem; border: 1px solid transparent; border-radius: 0.333rem; background: transparent; color: var(--muted); font: inherit; cursor: pointer; }
  .compact-nav button[aria-pressed="true"] { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-text); }
  .compact-nav button:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: 0.1667rem; }
  .compact-nav button span { margin-inline-start: 0.333rem; }
  .panel-heading, .list-heading { display: flex; align-items: center; justify-content: space-between; gap: 1rem; }
  h2, h3, p { margin: 0; }
  h2 { font-size: 1.25rem; font-weight: 650; }
  h3 { font-size: 1.0833rem; font-weight: 600; }
  p { color: var(--muted); line-height: 1.5; }
  .count { flex: none; padding: 0.333rem 0.667rem; border: 1px solid var(--border); border-radius: 1rem; color: var(--muted); background: var(--surface); }
  .panels-viewport { flex: 1; min-height: 0; }
  .panels-viewport :global(.workspace-scroll > [data-scroll-area-viewport] > [data-scroll-area-content]) { height: 100%; }
  .panels { display: grid; grid-template-columns: var(--left-width) 0 minmax(22rem, 1fr) 0 var(--right-width); min-width: calc(var(--left-width) + 22rem + var(--right-width)); height: 100%; }
  .panel { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: var(--panel); overflow: hidden; }
  #files-panel, #queue-panel { container-type: inline-size; container-name: sidebar; }
  .settings-panel { background: transparent; }
  .panel-divider { position: relative; z-index: 2; width: 1rem; margin-inline-start: -0.5rem; cursor: col-resize; touch-action: none; }
  .panel-divider::after { content: ""; position: absolute; inset-block: 0; inset-inline-start: 50%; width: 1px; background: var(--border); }
  .panel-divider:hover::after, .panel-divider:focus-visible::after, .panel-divider[data-resizing]::after { width: 0.1667rem; background: var(--accent); }
  .panel-divider:focus-visible { outline: none; }
  @media (forced-colors: active) { .panel-divider:focus-visible::after { background: Highlight; } }
  .panel-heading { box-sizing: border-box; flex: none; height: 3.5rem; padding: 0.5rem 1.167rem; }
  .queue-heading-actions { display: flex; align-items: center; gap: 0.5rem; }
  .bulk-edit-toggle { display: flex; align-items: center; gap: 0.5rem; white-space: nowrap; }
  @container sidebar (max-width: 27rem) {
    #queue-panel .panel-heading { height: auto; min-height: 3.5rem; flex-wrap: wrap; gap: 0.333rem 0.667rem; }
    #queue-panel .queue-heading-actions { flex: 1 0 100%; justify-content: space-between; }
  }
  .dialog-error { color: var(--error); }
  .panel-scroll { flex: 1; min-height: 0; min-width: 0; }
  .panel-footer { flex: none; display: flex; padding: 1rem; }
  .panel-footer :global(button) { flex: 1; }
  .file-footer { flex-direction: column; gap: 0.667rem; margin-block-start: auto; }
  .files-scroll { position: relative; }
  .files-scroll.has-files { flex: 0 1 var(--file-list-height); }
  .compact-drop { box-sizing: border-box; display: flex; flex: 1 0 4rem; align-items: center; min-height: 4rem; padding: 0 1rem; }
  .compact-drop .drop-zone { box-sizing: border-box; flex: 1; height: 100%; max-height: 25rem; }
  .file-toolbar-group { flex: none; display: flex; justify-content: center; align-items: flex-start; gap: 0.5rem; min-width: 0; margin: 0 0.667rem 0.5rem; }
  .panel :global(.file-toolbar) { flex: none; display: flex; flex-wrap: wrap; gap: 0.5rem; overflow: visible; padding: 0 1rem 0.5rem; border: 0; border-radius: 0; background: transparent; }
  .panel :global(.file-toolbar .toolbar-action) { flex: 1 1 4.75rem; display: inline-flex; flex-direction: column; gap: 0.1667rem; min-height: 4rem; padding: 0.333rem; font-size: 0.9167rem; white-space: nowrap; }
  .panel :global(.file-toolbar .selection-toggle) { flex-basis: 5.5rem; }
  .panel :global(.files-action-toolbar) { align-self: center; justify-content: center; flex-wrap: nowrap; gap: 0.25rem; width: max-content; max-inline-size: calc(100% - 1.334rem); margin: 0 0.667rem 0.5rem; padding: 0.333rem; border-radius: 0.333rem; background: var(--surface); background: color-mix(in srgb, var(--surface) 80%, transparent); }
  .file-toolbar-group :global(.files-action-toolbar) { flex: 0 1 auto; min-width: 0; margin: 0; }
  .panel :global(.files-action-toolbar .toolbar-action) { flex: 0 0 auto; min-width: 2.75rem; min-height: 2.75rem; flex-direction: row; gap: 0.333rem; padding-inline: 0.5rem; border-radius: 0.333rem; color: var(--muted); }
  .panel :global(.files-action-toolbar .toolbar-separator) { align-self: center; height: 1.5rem; min-height: 0; background: var(--border); }
  .panel :global(.files-action-toolbar .selection-toggle) { flex-basis: 5rem; }
  .panel :global(.files-action-toolbar .toolbar-action:hover:not(:disabled)) { background: var(--hover); color: var(--text); }
  .panel :global(.files-action-toolbar .toolbar-action:active:not(:disabled)) { background: var(--accent-soft); color: var(--accent-text); }
  .panel :global(.files-action-toolbar .toolbar-danger:not(:disabled)) { color: var(--error); }
  .panel :global(.files-action-toolbar .toolbar-danger:hover:not(:disabled)) { background: color-mix(in srgb, var(--error) 14%, transparent); color: var(--error); }
  .panel :global(.files-action-toolbar .toolbar-danger:active:not(:disabled)) { background: color-mix(in srgb, var(--error) 24%, transparent); }
  .panel :global(.files-action-toolbar .toolbar-action:focus-visible) { outline: 0.1667rem solid var(--accent); outline-offset: -0.1667rem; }
  @container sidebar (max-width: 42rem) {
    .panel :global(.files-action-toolbar :is([aria-label="Group selected files"], [aria-label="Group selected queue items"]) .toolbar-label) { display: none; }
  }
  @container sidebar (max-width: 37rem) {
    .panel :global(.files-action-toolbar :is([aria-label="Clear inputs"], [aria-label="Clear queue"]) .toolbar-label) { display: none; }
  }
  @container sidebar (max-width: 33rem) {
    .panel :global(.files-action-toolbar .toolbar-danger .toolbar-label) { display: none; }
  }
  @container sidebar (max-width: 30rem) {
    .panel :global(.files-action-toolbar :is([aria-label="Invert file selection"], [aria-label="Invert queue selection"]) .toolbar-label) { display: none; }
  }
  @container sidebar (max-width: 27rem) {
    .panel :global(.files-action-toolbar :is([aria-label="Deselect all files"], [aria-label="Deselect all queued items"]) .toolbar-label) { display: none; }
  }
  @container sidebar (max-width: 24rem) {
    .panel :global(.files-action-toolbar .toolbar-label) { display: none; }
    .panel :global(.files-action-toolbar .toolbar-action) { min-width: 2.15rem; padding-inline: 0.25rem; }
  }
  .panel :global(.files-action-toolbar.queue-clear-only [aria-label="Clear queue"] .toolbar-label) { display: inline; }
  .panel-content { box-sizing: border-box; display: flex; flex-direction: column; align-items: stretch; gap: 1rem; padding: 0.667rem; min-width: 0; }
  .grouped-list { min-width: 0; }
  .grouped-list > div + div:not(.group-wrapper) { border-block-start: 1px solid var(--border); }
  .grouped-list > .group-wrapper + div:not(.group-wrapper) { border-block-start: 1px solid transparent; }
  .group-wrapper { position: relative; margin-block: 0.5rem; border: 1px solid var(--workspace-border); border-radius: 0.333rem; background: color-mix(in srgb, var(--panel) 90%, black); }
  .group-wrapper.group-drop-target { outline: 0.1667rem solid var(--accent); outline-offset: -0.1667rem; }
  .drop-insertion-marker { position: fixed; z-index: 1100; height: 0.1667rem; border-radius: 1rem; background: var(--accent); pointer-events: none; }
  .group-recovery { display: flex; align-items: center; justify-content: space-between; gap: 0.667rem; padding: 0.5rem 1rem; color: var(--error); }
  .settings-content { width: 100%; max-inline-size: calc(var(--settings-content-max-inline-size) + 2.666rem); margin-inline: auto; padding: 1.333rem; }
  .settings-reset-all { display: flex; justify-content: flex-end; }
  .drop-zone, .queue-empty { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.75rem; padding: 2rem 1rem; text-align: center; color: var(--muted); }
  .drop-zone { min-height: 13rem; border: 2px dashed var(--drop-border); border-radius: 0.667rem; background: var(--page); }
  .drop-zone.drop-compact { min-height: 0; padding: 0.833rem; }
  .drop-zone.drop-active { border-color: var(--accent); background: var(--accent-soft); }
  .drop-zone strong, .queue-empty strong { color: var(--text); }
  .drop-zone span, .queue-empty span { line-height: 1.5; }
  .drop-icon { display: grid; place-items: center; width: 3rem; height: 3rem; border-radius: 50%; background: var(--accent-soft); color: var(--accent-text); font-size: 1.7rem; }
  .list-heading span, .hint { color: var(--muted); }
  .preview-hint { display: flex; align-items: center; gap: 0.333rem; color: var(--muted); }
  .settings-snapshot { display: flex; align-items: center; gap: 0.333rem; color: var(--muted); }
  .move-confirm-option { display: flex; align-items: center; gap: 0.667rem; }
  :global(.folder-choice-options) { gap: 0.5rem; }
  .folder-choice-option { display: flex; align-items: center; gap: 0.833rem; padding: 0.75rem 0.833rem; border: 1px solid var(--border); border-radius: 0.5rem; background: var(--panel); cursor: pointer; transition: background-color 150ms ease, border-color 150ms ease; }
  .folder-choice-option:hover { background: var(--hover); }
  .folder-choice-option.selected { border-color: var(--accent); background: var(--accent-soft); }
  .folder-choice-option span { display: flex; flex-direction: column; gap: 0.167rem; }
  .folder-choice-option small { color: var(--muted); font-size: 0.9167rem; }
  .folder-choice-heading { margin: 0; font-size: 1rem; font-weight: 600; }
  @media (prefers-reduced-motion: reduce) { .folder-choice-option { transition: none; } }
  .folder-scanning { padding: 0.5rem 1rem; color: var(--muted); }
  .empty-list { min-height: 5rem; padding: 1rem; border: 1px solid var(--border); border-radius: 0.5rem; color: var(--muted); background: var(--page); }
  .input-list, .queue-items { margin: 0; padding: 0; list-style: none; user-select: none; }
  .input-list li + li, .queue-items li + li { border-top: 1px solid var(--border); }
  .input-list li { display: flex; align-items: center; padding-inline-end: 0.333rem; }
  .input-list li.checked { background: color-mix(in srgb, var(--accent) 7%, transparent); }
  .queue-items li.bulk-selected { background: color-mix(in srgb, var(--accent) 7%, transparent); }
  .input-list label { display: flex; flex: 1; min-width: 0; align-items: center; gap: 0.667rem; padding: 0.667rem; cursor: pointer; }
  .input-list input { flex: none; margin: 0; accent-color: var(--accent); }
  .input-path { display: flex; align-items: center; flex: 1; min-width: 0; height: 2.8em; line-height: 1.4; overflow: hidden; overflow-wrap: anywhere; word-break: break-all; user-select: none; }
  .input-list input:not(:checked) + .input-path { opacity: 0.55; }
  .queue-items li.bulk-unselected .input-path { opacity: 0.55; }
  @media (prefers-reduced-motion: no-preference) {
    .input-list li, .queue-items li { transition: background-color 150ms ease; }
    .input-list .input-path, .queue-items .input-path { transition: opacity 150ms ease; }
  }
  .input-path-content { display: block; width: 100%; max-height: 2.8em; overflow: hidden; }
  .path-directory { color: var(--muted); opacity: 0.78; }
  .path-filename { color: var(--filename-text); }
  .actions { display: flex; flex-wrap: wrap; gap: 0.667rem; }
  .card { display: flex; flex-direction: column; gap: 1rem; padding: 0 0 1rem; border-bottom: 1px solid var(--border); }
  .settings-panel :global(.settings-tabs) { display: flex; flex: 1; flex-direction: column; min-height: 0; }
  .settings-panel .panel-heading { justify-content: center; padding-top: 0.833rem; }
  .settings-panel :global(.settings-tab-list) { position: relative; align-self: stretch; align-items: center; gap: 0.333rem; overflow: visible; padding: 0; border: 0; border-radius: 0; background: transparent; }
  .settings-panel :global(.settings-tab-list [data-tabs-trigger]) { box-sizing: border-box; position: relative; z-index: 1; display: inline-flex; align-items: center; gap: 0.5rem; height: 2.667rem; min-height: 2.667rem; padding: 0.333rem 1.25rem; border: 0; border-radius: 0.333rem; color: var(--muted); }
  .settings-panel :global(.settings-tab-list [data-tabs-trigger]:hover) { background: var(--hover); color: var(--text); }
  .settings-panel :global(.settings-tab-list [data-tabs-trigger][data-state="active"]) { background: var(--accent-soft); color: var(--text); }
  .tab-indicator { position: absolute; z-index: 2; top: 50%; height: 2.667rem; transform: translateY(-50%); opacity: 0; pointer-events: none; }
  .tab-indicator.ready { opacity: 1; }
  .tab-indicator::after { content: ""; position: absolute; inset-inline: 1.25rem; bottom: 0.25rem; height: 0.1667rem; border-radius: 1rem; background: var(--accent); }
  @media (prefers-reduced-motion: no-preference) {
    .tab-indicator { transition: left 200ms ease, width 200ms ease; }
  }
  .settings-panel :global(.settings-tab-content) { display: flex; flex-direction: column; gap: 1.75rem; margin: 0; padding: 0; border: 0; background: transparent; }
  .settings-panel :global(.settings-tab-content[hidden]) { display: none; }
  .settings-panel :global(.settings-tab-content:focus-visible) { outline: none; }
  .tab-state { box-sizing: border-box; width: 2.75rem; padding: 0.0833rem 0.4167rem; border-radius: 0.333rem; background: var(--panel); color: var(--muted); font-size: 0.9167rem; font-weight: 500; line-height: 1.4; text-align: center; }
  .tab-state.enabled { background: var(--accent-active); color: var(--accent-text); }
  .settings-content :global(.setting-row .setting-copy) { flex-basis: 10rem; }
  .settings-content :global(.setting-row .setting-control) { flex: 0 1 18rem; flex-wrap: nowrap; }
  .settings-content :global(.setting-row .ui-form-select-trigger),
  .settings-content :global(.setting-row .setting-control .parallel-input) { flex: 1 1 0; width: 100%; }
  .parallel-input { box-sizing: border-box; min-height: 2.5rem; padding: 0.4rem 0.667rem; border: 1px solid var(--border); border-radius: 0.4rem; background: var(--surface); color: var(--text); font: inherit; }
  .parallel-input:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: -0.1667rem; }
  .queue-list { background: transparent; }
  .queue-entry { display: flex; align-items: center; gap: 0.5rem; padding-inline: 0 0.667rem; }
  .queue-entry-readonly { padding-inline-start: 0.667rem; }
  .queue-select { display: flex; flex: 1; min-width: 0; align-items: center; gap: 0.667rem; padding: 0.667rem 0; }
  .queue-select.selecting { cursor: pointer; }
  .queue-select input { flex: none; margin: 0; accent-color: var(--accent); }
  .queue-select input:disabled { display: none; }
  .queue-meta { display: flex; flex: none; flex-direction: column; align-items: flex-end; gap: 0.25rem; }
  .compression-badge { padding: 0.0833rem 0.4167rem; border-radius: 0.333rem; background: var(--accent-soft); color: var(--accent-text); font-size: 0.9167rem; line-height: 1.4; }
  .method-badge { padding: 0.0833rem 0.4167rem; border-radius: 0.333rem; background: var(--surface); color: var(--text); font-size: 0.9167rem; line-height: 1.4; }
  .queue-remove, .file-move { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 2.5rem; height: 2.5rem; padding: 0; border: 0; border-radius: 0.333rem; background: transparent; color: var(--muted); cursor: pointer; }
  .queue-remove:hover:enabled, .file-move:hover:enabled { background: var(--hover); color: var(--text); }
  .queue-remove:disabled, .file-move:disabled { opacity: 0.55; cursor: not-allowed; }
  .queue-remove:focus-visible, .file-move:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: -0.1667rem; }
  @media (prefers-reduced-motion: no-preference) { .queue-remove, .file-move { transition: background-color 150ms ease, color 150ms ease; } }
  .queue-fixed { flex: none; display: flex; flex-direction: column; gap: 0.667rem; padding: 0.667rem; }
  .queue-fixed .log { min-height: 2rem; }
  .queue-empty { min-height: 10rem; }
  .log { min-height: 6rem; max-height: 9rem; overflow: auto; color: var(--muted); font-family: Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
  .cleanup-scope { max-height: 12rem; overflow: auto; overflow-wrap: anywhere; }
  @media (max-width: 1100px) {
    .compact-nav-medium { display: flex; }
    .panels { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); min-width: 0; }
    .panel-divider { display: none; }
    .panels[data-side="files"] #queue-panel,
    .panels[data-side="queue"] #files-panel { display: none; }
    .settings-panel { border-inline-start: 1px solid var(--border); }
    .panels[data-side="queue"] .settings-panel { border-inline-start: 0; border-inline-end: 1px solid var(--border); }
  }
  @media (max-width: 760px) {
    .compact-nav-medium { display: none; }
    .compact-nav-small { display: flex; }
    .panels { grid-template-columns: minmax(0, 1fr); }
    .panels #files-panel, .panels #settings-panel, .panels #queue-panel,
    .panels[data-side="files"] #queue-panel, .panels[data-side="queue"] #files-panel { display: none; }
    .panels[data-view="files"] #files-panel,
    .panels[data-view="settings"] #settings-panel,
    .panels[data-view="queue"] #queue-panel { display: flex; }
    .settings-panel, .panels[data-side="queue"] .settings-panel { border: 0; }
  }
</style>
