# Zip Batch Compress

A small Tauri batch compression preview. It accepts dropped file and folder paths and saves a queue; it does not read file contents, modify, compress, or delete those files. Folder drops can enumerate immediate children or recursively enumerate files without following folder links.

## Launch the development app

Double-click **Launch Zip Batch Compress.bat**. It starts the development app with hot reload; keep the console window open while using it. The first run may take a few minutes to compile Rust. It requires Node.js, pnpm, and the Rust Windows MSVC toolchain. The project pins pnpm 12.29.0.

Drop files or folders onto the Files area and add them to the queue. Each queue item retains the settings chosen when it was added. File processing and archive actions are not connected yet. The app saves the queue, file list, selections, and settings locally and remembers its theme and window position, size, and maximized state. Development and release builds have separate storage.

## Run from a terminal

From this folder in PowerShell:

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'DragDropPaths\target'
pnpm install
pnpm tauri dev
```

`pnpm test` checks path-list persistence, and `pnpm build` checks the frontend. `pnpm tauri build --no-bundle` builds the executable without starting it. The launcher stores Rust build output in the local app data folder.

## Review the interface

Check the layout and controls at different window sizes and in light and dark themes. Verify dropped paths and queue entries using disposable test files. Compression and companion-file grouping are visual previews only.
