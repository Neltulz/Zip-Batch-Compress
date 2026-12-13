<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import icon from "../src-tauri/icons/icon.ico?url";
  import type { ThemePreference } from "./theme";
  import { Dialog } from "./lib/components/ui/overlays";

  let { onClear, onRestore, theme, onThemeChange }: { onClear: () => void; onRestore: () => void; theme: ThemePreference; onThemeChange: (theme: ThemePreference) => void } = $props();
  let version = $state("");
  let error = $state("");
  let about = $state(false);
  let aboutSessionReady = $state(false);
  let menuBar: HTMLElement;
  let helpMenu: HTMLElement;
  let menuPointerActive = false;

  function menuPointerDown(event: PointerEvent) {
    if (event.isPrimary && event.button === 0) menuPointerActive = true;
  }
  function menuPointerEnter(event: PointerEvent) {
    const next = event.currentTarget instanceof HTMLElement ? event.currentTarget.closest("details") : null;
    if (!next || (!menuPointerActive && !menuBar?.querySelector("details[open]"))) return;
    if (!next.open) {
      closeMenus();
      next.open = true;
    }
  }
  function menuPointerEnd() { menuPointerActive = false; }

  function closeMenus() {
    menuBar?.querySelectorAll("details[open]").forEach((menu) => menu.removeAttribute("open"));
  }
  function outsideMenu(event: PointerEvent) {
    if (event.target instanceof Node && !menuBar?.contains(event.target)) closeMenus();
  }
  function menuKey(event: KeyboardEvent) {
    if (event.key === "Escape") closeMenus();
  }
  const window = getCurrentWindow();

  onMount(() => {
    let disposed = false;
    try {
      const saved = sessionStorage.getItem("about-dialog:hmr:v1");
      if (saved !== null && saved !== "open") throw new Error("Invalid dialog state");
      about = saved === "open";
      aboutSessionReady = true;
    } catch { error = "Could not restore the About dialog."; }
    getVersion().then((value) => { if (!disposed) version = value; })
      .catch(() => { if (!disposed) error = "Could not read the application version."; });
    return () => { disposed = true; };
  });

  $effect(() => {
    if (!aboutSessionReady) return;
    try {
      if (about) sessionStorage.setItem("about-dialog:hmr:v1", "open");
      else sessionStorage.removeItem("about-dialog:hmr:v1");
    } catch { error = "Could not save the About dialog for hot reload."; }
  });

  async function control(action: "minimize" | "maximize" | "close") {
    try {
      if (action === "minimize") await window.minimize();
      else if (action === "maximize") await window.toggleMaximize();
      else await window.close();
      error = "";
    } catch {
      error = `Could not ${action} the window.`;
    }
  }
</script>

<svelte:window onpointerdown={outsideMenu} onpointerup={menuPointerEnd} onpointercancel={menuPointerEnd} onkeydown={menuKey} />
<header class="titlebar" data-tauri-drag-region>
  <div class="identity" data-tauri-drag-region>
    <img src={icon} alt="" width="20" height="20" data-tauri-drag-region />
    <span data-tauri-drag-region>Zip Batch Compress</span>
    {#if version}<span class="version" data-tauri-drag-region>v{version}</span>{/if}
  </div>
  <nav bind:this={menuBar} class="menu-bar" aria-label="Application menu">
    <details name="menu"><summary onpointerdown={menuPointerDown} onpointerenter={menuPointerEnter}>File</summary><div class="menu"><button type="button" onclick={() => { closeMenus(); onClear(); }}>Clear inputs</button><button type="button" onclick={() => { closeMenus(); onRestore(); }}>Restore previous session…</button><button type="button" onclick={() => { closeMenus(); void control("close"); }}>Exit</button></div></details>
    <details name="menu"><summary onpointerdown={menuPointerDown} onpointerenter={menuPointerEnter}>Edit</summary><div class="menu"><span>No edit actions yet</span></div></details>
    <details name="menu"><summary onpointerdown={menuPointerDown} onpointerenter={menuPointerEnter}>View</summary><div class="menu">
      <button type="button" onclick={() => { closeMenus(); void control("minimize"); }}>Minimize</button>
      <button type="button" onclick={() => { closeMenus(); void control("maximize"); }}>Maximize or restore</button>
      <span class="menu-label">Theme</span>
      {#each ["system", "light", "dark"] as option}
        {@const preference = option as ThemePreference}
        <button type="button" aria-pressed={theme === preference} onclick={() => { closeMenus(); onThemeChange(preference); }}>
          {theme === preference ? "✓ " : "　"}{preference === "system" ? "Use system default" : preference === "light" ? "Light" : "Dark"}
        </button>
      {/each}
    </div></details>
    <details name="menu"><summary onpointerdown={menuPointerDown} onpointerenter={menuPointerEnter}>Tools</summary><div class="menu"><span>No tools yet</span></div></details>
    <details name="menu"><summary bind:this={helpMenu} onpointerdown={menuPointerDown} onpointerenter={menuPointerEnter}>Help</summary><div class="menu"><button type="button" onclick={() => { closeMenus(); about = true; }}>About</button></div></details>
  </nav>
  <div class="spacer" data-tauri-drag-region></div>
  <div class="window-controls">
    <button type="button" aria-label="Minimize" onclick={() => control("minimize")}>&#x2212;</button>
    <button type="button" aria-label="Maximize or restore" onclick={() => control("maximize")}>&#x25a1;</button>
    <button class="close" type="button" aria-label="Close" onclick={() => control("close")}>&#x2715;</button>
  </div>
</header>

<Dialog.Root bind:open={about}>
  <Dialog.Content onCloseAutoFocus={(event) => { event.preventDefault(); helpMenu?.focus(); }}>
    <Dialog.Title>About Zip Batch Compress</Dialog.Title>
    <Dialog.Description>A batch compression interface preview.</Dialog.Description>
    <p>Zip Batch Compress{version ? ` v${version}` : ""}</p>
    <div class="ui-dialog-actions"><Dialog.Close>Close</Dialog.Close></div>
  </Dialog.Content>
</Dialog.Root>
{#if error}<p class="notice error" role="alert">{error}</p>{/if}

<style>
  .titlebar { box-sizing: border-box; position: relative; z-index: 10; flex: none; height: 40px; display: flex; align-items: center; border-bottom: 1px solid var(--workspace-border); background: var(--title); color: var(--title-text); user-select: none; }
  .identity { display: flex; align-items: center; gap: 8px; padding-left: 12px; font-size: 1rem; white-space: nowrap; }
  .version { color: var(--title-muted); font-size: 1rem; }
  .spacer { flex: 1; min-width: 0; height: 100%; }
  .window-controls { display: flex; height: 100%; }
  .window-controls button { width: 46px; border: 0; background: transparent; color: inherit; font-size: 1.5rem; }
  .window-controls button:hover { background: var(--hover); }
  .window-controls .close:hover { background: #c42b1c; }
  .menu-bar { display: flex; flex: none; gap: 2px; margin-left: 12px; color: var(--title-text); }
  details { position: relative; }
  summary { list-style: none; cursor: pointer; padding: 6px 10px; font-size: 1rem; }
  summary::-webkit-details-marker { display: none; }
  summary:hover, details[open] summary { background: var(--hover); }
  .menu { position: absolute; z-index: 5; top: 100%; left: 0; min-width: 180px; padding: 4px; background: var(--surface); color: var(--text); border: 1px solid var(--border); box-shadow: 0 4px 12px #0002; }
  .menu button, .menu span { display: block; box-sizing: border-box; width: 100%; padding: 7px 10px; font: inherit; font-size: 1rem; text-align: left; white-space: nowrap; }
  .menu button { border: 0; background: transparent; cursor: pointer; }
  .menu button:hover { background: var(--hover); }
  .menu span { color: var(--muted); }
  .menu .menu-label { border-top: 1px solid var(--border); margin-top: 4px; }
  .notice { margin: 8px 12px; font-size: 1rem; }
  .error { color: var(--error); }
  button:focus-visible, summary:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  @media (prefers-reduced-motion: no-preference) {
    .window-controls button, summary, .menu button { transition: background-color 150ms ease, color 150ms ease; }
  }
</style>
