# Windows release

Run `pnpm release:windows` from the repository on x64 Windows after installing
the project's pinned pnpm, Rust MSVC prerequisites, and Inno Setup 6.3 or later.
This checks bundled 7-Zip hashes, builds the frontend and native app, verifies
the executable's version, and compiles the Inno installer into `release/`.
It does not launch the app, run the installer, or alter an installed version.

The executable and exact installed payload remain in the unique
`.release-work/payload-*/` directory printed by the script. The output installer
has a `.sha256` companion file. Generated files are ignored by Git; the official
7-Zip runtime files and notices in `src-tauri/resources/7zip/` are source assets
and must be included when distributing this repository.

To use a compiler installed elsewhere:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows-release.ps1 -InnoCompiler 'D:\Tools\Inno Setup\ISCC.exe'
```

`-SkipBuild` packages an already-built executable only when its embedded version
matches the release metadata. Use this only immediately after a successful build
of the current sources. Output uses the launcher's existing
`%LOCALAPPDATA%\DragDropPaths\target` unless `CARGO_TARGET_DIR` is explicitly set.

The Windows resource layout is `{app}/7zip/7z.exe` and `{app}/7zip/7z.dll`, matching
Tauri's `resource_dir()` on Windows. Only official unmodified x64 binaries are
bundled. Upstream download hashes were checked against the official release's
GitHub asset metadata. The version, hashes, origin, and source links are recorded
in `distribution.json` and `NOTICE.txt`. See the [7-Zip distribution guidance](https://www.7-zip.org/faq.html)
and bundled license texts. No system 7-Zip installation is installed or modified.

The stable Inno AppId is `{16862149-A541-4E10-AD77-8FF551626AD7}`. Keep it unchanged
in future releases. Setup checks only this exact application's uninstall key in
both registry views and install scopes. It blocks downgrades and scope changes,
then removes the detected version before copying the new one. Missing, invalid,
or unsuccessful uninstallers stop the upgrade with an error. No wildcard install
directory removal or user-data deletion is performed. Portable/dev builds have
no uninstall registration and are not detected as installed versions.

Microsoft Edge WebView2 Evergreen Runtime is required and detected before setup
continues, using [Microsoft's documented registry keys](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution#detect-if-a-webview2-runtime-is-already-installed).
It is not bundled to avoid a large fixed runtime and is not downloaded silently.

The installer is unsigned. Compilation and automated archive tests do not verify
Windows prompts or an install/upgrade/uninstall lifecycle. For manual lifecycle
verification, use a disposable Windows VM or test account with disposable app
data: install an older fixture build, upgrade, verify downgrade refusal and
failure handling, then uninstall and confirm saved settings and original test
files remain. Do not exercise an actual user's installation for destructive tests.
