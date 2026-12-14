# Zip Batch Compress

A small Tauri batch compressor with a Svelte interface and Rust background engine. It accepts dropped files and folders, saves a queue, and creates verified 7z and zip archives using bundled official 7-Zip. Folder drops can enumerate immediate children or recursively enumerate files without following folder links.

## Launch the development app

Double-click **Launch Zip Batch Compress.bat**. It starts the development app with hot reload; keep the console window open while using it. The first run may take a few minutes to compile Rust. It requires Node.js, pnpm, and the Rust Windows MSVC toolchain. The project pins pnpm 12.29.0.

Drop files or folders onto the Files area and add them to the queue. Each queue item retains the settings chosen when it was added. Start runs the queue off the UI thread; Stop requests cancellation. The app saves the queue, file list, selections, and settings locally and remembers its theme and window position, size, and maximized state. Development and release builds have separate storage.

## Run from a terminal

From this folder in PowerShell:

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'DragDropPaths\target'
pnpm install
pnpm tauri dev
```

`pnpm test` checks frontend state and persistence, and `pnpm build` checks the frontend. `pnpm tauri build --no-bundle` builds the executable without starting it. The launcher stores Rust build output in the local app data folder.

`pnpm release:windows` builds the app and compiles the Inno Setup installer, without launching either. Inno Setup 6.3 or later is required. The installer includes 7-Zip and its notices, checks for WebView2 Runtime, and removes previous installations registered with the same stable installer AppId before upgrading. It preserves saved app data and source files and stops on uninstall errors. See [installer documentation](installer/README.md).

## Review the interface

Check the layout and controls at different window sizes and in light and dark themes. Verify compression, progress, cancellation, archive conflicts, and original-file actions using disposable test files only. Every queued archive must pass entry and extracted SHA-256 verification before originals can be moved or recycled. Keeping, moving, and recycling are distinct actions. Recycling operates on verified files individually, including folder contents and companions. Folder shells remain; changed, new, locked, failed, or uncertain members do not authorize recycling and appear in file outcomes. Partial cleanup must show accurate recycled, retained, failed, and recovery counts. Permanent deletion remains unavailable. Do not use real files for destructive cleanup tests. Installer lifecycle checks should use a disposable Windows VM or test account; compilation alone does not verify installation or upgrades.

Recycle Bin uses a dedicated STA worker after validated same-volume capture into uniquely owned staging and a durable per-file recovery journal. The batch confirmation covers the remaining Shell handoff gap after final identity, SHA-256, and alternate-stream checks. A concurrent change can still cross that gap. Cloud removals can sync, including through Dropbox. Shell callbacks veto any permanent-delete plan and require a returned Recycle Bin item with matching identity before reporting success. Lock acquisition and eligible pre-handoff sharing retries are bounded, with fresh checks. An uncertain or partly completed handoff is never replayed automatically.

For manual UI verification, use disposable folders and files to confirm one warning before the batch, no per-file prompts, successful verified members proceeding alongside retained changed/new/locked members, untouched folder shells, and accurate partial results. Open Recovery after an interruption and restart. Windows Recycle Bin Restore returns a file to its staging path; refresh Recovery and use Restore to original. Confirm an existing original path is never overwritten and uncertain records remain reviewable. Recovery opens in-app details, without launching Explorer, and does not automatically pull files from the Recycle Bin. Keep durable journals and recovery directories until resolved. Native Shell integration tests must opt into recycling uniquely created temporary fixtures and restore only exact returned Shell receipts; they must not enumerate or empty the Recycle Bin.

Safe capture requires a supported same-volume filesystem operation. Unsupported capture, network paths, cloud-provider behavior, or Shell path limits fail closed per file. Disposable local integration tests do not establish UNC, live Dropbox, other cloud-provider, or every long-path configuration support. No GUI, screen capture, or real cloud data is needed for automated verification.

Permanent deletion remains blocked because the cleanup handle locks the default data stream, while Windows maintains [sharing modes per stream](https://learn.microsoft.com/en-us/windows/win32/fileio/file-streams). The native regression test `cleanup_identity_lock_does_not_freeze_new_alternate_streams` demonstrates that a new, unarchived alternate stream can be created while that exact cleanup handle remains open. An extra stream check immediately before deletion still leaves a race. [Oplocks also apply per stream](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/oplock-overview), so adding a default-stream oplock does not establish protection for future streams.

Marking the file delete-pending before checking its streams does not safely close this gap: [the file is then scheduled for deletion when its handles close](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntddk/ns-ntddk-_file_disposition_information). A process failure between marking it and rejecting an unarchived stream could delete that data before validation completes. No atomic validate-and-delete primitive protecting every stream has been established for the supported local, cloud, and UNC paths. Originals therefore remain in place; a move retains the complete file and its streams.
