# Zip Batch Compress

Zip Batch Compress is an early batch compression preview. You can drop files and folders into a queue; it does not yet create archives or change your files.

## Open the app

Double-click **Launch Zip Batch Compress.bat**. Keep the console window open while using the app. The first launch may take a few minutes.

The launcher requires Node.js, pnpm, and Rust to be installed. See [launch instructions](TAURI-PROTOTYPE.md) if you need more detail.

Choose **View → Theme** to use light, dark, or your system default appearance. The app remembers its window position and size.

Drop files or folders onto the Files area, choose settings, and select **Move to queue**. New items start unchecked; use the checkboxes to choose what to queue. The queue and file list are saved locally. Compression and original-file actions are not available yet.

When you drop folders, you can add each folder as one item, add its immediate contents as a group, or add its files recursively as a group. Folder links are skipped when scanning. You can change the default behavior under **Settings → Folder drops**.
