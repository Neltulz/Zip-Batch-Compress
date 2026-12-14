# Zip Batch Compress

Zip Batch Compress is a Windows batch compressor built with Tauri, Svelte, and Rust. It creates 7z and zip archives using a bundled official 7-Zip command-line runtime.

## Open the app

For an installed build, run the installer from `release/` and open **Zip Batch Compress** from the Start menu. It requires 64-bit Windows 10 or later and Microsoft Edge WebView2 Runtime; a separate 7-Zip installation is not needed.

For development, double-click **Launch Zip Batch Compress.bat**. Keep the console window open while using the app. The first launch may take a few minutes.

The launcher requires Node.js, pnpm, and Rust to be installed. See [launch instructions](TAURI-PROTOTYPE.md) if you need more detail.

Choose **View → Theme** to use light, dark, or your system default appearance. The app remembers its window position and size.

Drop files or folders onto the Files area, choose settings, and select **Move to queue**. New items start unchecked; use the checkboxes to choose what to queue. Start runs the queued jobs in the background, with progress, results, logs, and cancellation. The queue and file list are saved locally.

Archives are checked for expected entries and extracted SHA-256 content before publication or original-file cleanup. Existing destinations are never silently overwritten. Original actions require batch confirmation and run only after every queued archive passes verification. Review per-item results if cleanup partly succeeds. Clearing a list removes saved entries, not source files.

Originals can be kept, moved to a subfolder, or sent to the Windows Recycle Bin. Recycling handles verified files individually, including files inside a queued folder and verified companion files. Folder shells remain. Changed, newly added, locked, or uncertain files are retained or reported for recovery, while other eligible files can proceed. The result includes per-file outcomes and recycled, retained, failed, and recovery counts. Partial cleanup is labeled explicitly. Permanent deletion remains unavailable, and recycling never falls back to it.

Before a file reaches the Shell, the app records its recovery information durably and captures the validated file into unique staging on the same volume. **Open Recovery** shows recovery records and paths after interruption or partial failure. Windows Recycle Bin **Restore** returns a file to its staging path; then refresh Recovery and use **Restore to original**. App restoration validates the staged file and refuses an existing destination. Keep recovery directories and journals until recovery is resolved. Recovery does not automatically retrieve items from the Recycle Bin or replay an uncertain recycle operation.

The single batch confirmation explains the remaining Shell handoff race: a concurrent change after the final identity, stream, and SHA-256 checks can still cross the handoff gap. Use this action only when accepting that risk; cloud-folder removals, including Dropbox, can sync to other devices. Lock retries are bounded. Paths that cannot support safe same-volume capture or Shell recycling fail closed per file; UNC, cloud, and long-path behavior depends on filesystem and Shell support and is not guaranteed by compilation alone.
Interrupted operations may retain partial temporary archives; these are never used to authorize original-file cleanup.

When you drop folders, you can add each folder as one item, add its immediate contents as a group, or add its files recursively as a group. Folder links are skipped when scanning. You can change the default behavior under **Settings → Folder drops**.

Build the Windows installer with `pnpm release:windows`. See [release instructions](installer/README.md) for prerequisites, upgrade behavior, licensing, and verification limits.
