# Agent Instructions

These instructions apply to this repository and its subdirectories.

## Language Contract

- This file uses two instruction strengths: **Hard Rules** and **Guidelines**.
- Hard rules use words like must, do not, always, never, required, and forbidden. Treat them as mandatory unless the user explicitly overrides them.
- Guidelines use words like prefer, prioritize, consider, and when practical. Follow them by default, using judgment when the codebase or task calls for a different choice.

## Hard Rules

### Project Scope And Compatibility

- Zip Batch Compress is a small Tauri 2 desktop project with a Svelte 5 / TypeScript frontend, Vite, and a Rust backend. Do not introduce Electron, a Node.js runtime backend, or PowerShell application infrastructure.
- The current application persists dropped paths and a queue, creates verified 7z and zip archives, and can keep originals, move them to a subfolder, or recycle verified files individually, including folder contents and companion files. Recycling uses same-volume capture with a durable recovery journal and no-overwrite restoration; folder shells and unverified files remain. Permanent deletion is unavailable and must fail closed. Do not add new filesystem operations unless requested.
- Read the affected source, configuration, and relevant project documentation before editing. `README.md` and `TAURI-PROTOTYPE.md` describe the current application and manual launch procedure.
- Keep work scoped. Do not begin an unsolicited application audit or rewrite, or import another project's guide system, backup formats, release milestones, or unrelated planning requirements.
- Preserve the project's declared TypeScript strictness, Svelte 5 conventions, Tauri 2 APIs, and Rust toolchain compatibility. Do not assume Electron or a particular Chromium version is available in the Tauri webview.

### Build And Execution

- Do not build, run, or execute the application unless the user explicitly asks; the user normally handles this manually.
- Do not run test, lint, typecheck, formatting, packaging, migration, backup, restore, verification, or maintenance scripts unless the user explicitly asks. This includes `pnpm test`, `pnpm build`, Tauri build/dev commands, and Cargo checks/tests/builds.
- Repository inspection, source searches, and Git status/diff inspection are permitted. Report actual validation; static inspection does not establish runtime correctness or a performance improvement.
- Do not launch an interactive GUI unless the user explicitly requests a launch. A launch request permits launching only, not observing or controlling the application.
- When interactive verification is needed, provide steps for the user to perform manually and request a written description of the result. Do not request screenshots or recordings. State any verification limitation clearly and continue permitted work.

### No Screen Control Or Device Access

- Do not take control of the user's screen, desktop, mouse, keyboard, browser, or application windows. Do not use computer-use tools, remote desktop tools, UI automation, simulated input, or equivalent mechanisms.
- Do not take, request, capture, or inspect screenshots, screen recordings, desktop streams, window captures, or other captures of the user's screen.
- Do not access, activate, view, listen to, record, or stream from the user's webcam, camera, microphone, or other audio/video capture devices.
- Do not read the user's clipboard, monitor keystrokes, inspect unrelated open windows or tabs, or otherwise observe the user's activity.
- Do not bypass these restrictions through shell commands, scripts, libraries, browser automation, helper applications, remote debugging, or delegated agents.
- A general request to run, test, debug, or inspect the project does not authorize any of these prohibited actions. Do not ask the user to relax these rules as a routine testing step.

### Package Management And Launching

- Use `pnpm` for JavaScript package-management commands. Do not use `npm` or `npx` unless explicitly instructed. Respect the `packageManager` version in `package.json` and preserve `pnpm-lock.yaml` consistency when dependencies change.
- Use Cargo for Rust dependencies and Rust-specific tooling when that work is authorized. Keep `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock` consistent.
- Do not install or update dependencies unless the requested work requires it. Do not change package versions, release-age exceptions, or lockfiles incidentally.
- Resolve launcher paths relative to the launcher directory. Preserve `Launch Zip Batch Compress.bat` working-directory handling and its `CARGO_TARGET_DIR` location under `%LOCALAPPDATA%\DragDropPaths\target` unless changing them is part of the request.

### Local-First Git Workflow

- Treat the project as local-first. Its location under `E:\_GitHub` does not imply a GitHub remote, PR, issue, or hosted workflow.
- Local Git may be used for status, diffs, and commit preparation. Do not assume history, branches, or remotes are complete; inspect working-tree files when in doubt.
- Do not create commits, branches, tags, or remotes, or push/pull/fetch, unless explicitly asked.
- Do not stage, amend, merge, rebase, or reset Git changes without explicit user approval.
- Preserve existing user changes. Leave modifications uncommitted and unstaged for manual review. When a commit description is requested, provide it for the user to commit manually unless also asked to commit.

### Local Filesystem And Path Safety

- Treat repository files, saved path lists, dropped paths, app-data folders, and generated artifacts as user-owned data.
- Do not delete, move, rename, replace, or mass-edit files unless the requested change authorizes it. Do not run cleanup commands such as `rimraf`, `del`, `Remove-Item`, or `rm -rf` unless explicitly asked.
- Do not modify files outside the workspace unless the user provides the target path and requests the change, or an applicable repository instruction explicitly authorizes that location.
- Explain broad movement or replacement before proceeding unless the user has already authorized the concrete scope.
- Treat paths as literal data. Use `-LiteralPath` for PowerShell filesystem operations and process argument arrays or appropriate native argument quoting. Never construct shell commands from dropped filenames or other user-controlled values.
- Preserve full path text, including spaces, Unicode, UNC paths, and long paths. Do not alter a displayed or persisted path merely to simplify presentation.
- Exercise filesystem mutations and destructive cleanup only against disposable test fixtures unless explicitly authorized otherwise. Never use the user's real dropped files to test cleanup behavior.
- Keep Recycle Bin, move, keep, and permanent-delete actions distinct. Default requested manual Windows deletion to the Recycle Bin; permanent deletion requires explicit authorization. Never silently fall back to permanent deletion. Warn when a requested deletion can sync through a cloud provider.

### Architecture: SRP And Separation Of Concerns

- Give components, modules, functions, and services one focused responsibility.
- Keep Svelte presentation and event handling, path-list state, persistence, validation, Rust/native operations, and application configuration distinct.
- Keep simple UI state, lifecycle handling, and inexpensive derivations local. Keep reusable persistence or domain logic independently callable, following the existing `src/path-storage.ts` boundary.
- Keep privileged filesystem/process work in focused Rust modules behind narrow Tauri commands when such functionality is requested. Frontend components must not become native service layers.
- Reuse existing owners. Colocate feature-specific components, helpers, stores, and types when a feature grows; introduce shared abstractions only when actually reused.
- Keep changes to `src/App.svelte` and `src-tauri/src/lib.rs` narrow. Before adding substantial workflow orchestration or native command wiring, identify a small, cohesive owner suited to this codebase.
- Do not split files solely to meet a size target or introduce controller classes and broad architecture rewrites for a small change. Preserve behavior and make the smallest safe structural improvement when scope limits refactoring.
- Keep long-running work off the UI thread. Dispose native resources and remove event listeners on teardown, including listeners whose asynchronous registration completes after the component has unmounted.

### Tauri And Native Boundaries

- Use the established Tauri APIs for webview events and typed commands for any new frontend-to-Rust operations. Do not add Electron preload bridges, Node.js imports, or generic shell execution to the frontend.
- Keep frontend request/response types, Rust command parameters/return values, command registration, and event payloads aligned. Expose narrow task-specific commands, never unrestricted filesystem or command-execution capabilities.
- Validate user-controlled inputs in the Rust/native boundary before filesystem or process operations; frontend validation alone is insufficient.
- Keep `src-tauri/capabilities/default.json` permissions limited to the requested functionality. Do not broaden capabilities or weaken the content security policy to work around an implementation problem.
- Do not concatenate shell commands containing paths or other user-controlled data. Use direct process invocation with separate arguments and controlled errors for failures.

### Types, Persistence, And UI Behavior

- Do not use TypeScript `any` to bypass type errors unless the user explicitly requests a temporary workaround. Use `unknown` plus validation for untrusted values.
- Use explicit types for shared command/event payloads, settings, and persisted records. Audit their consumers when a contract changes.
- Preserve validation of persisted data and visible handling of storage failures. Do not silently discard unknown persisted fields during a future normalization or migration unless the existing format intentionally does so.
- The current path list intentionally uses webview `localStorage` through `src/path-storage.ts`, with the versioned `drop-paths:v1` key. Preserve that behavior unless a persistence change is requested. Development and release webviews use separate storage, as documented.
- Window position, size, and maximized state use `tauri-plugin-window-state` in the Rust startup code. Preserve that focused owner; do not duplicate it in frontend storage. Do not change application identifiers or storage keys incidentally during a display-name change.
- Clear removes the saved path list, not any dropped files or folders. Keep that distinction in behavior and wording.
- New staged editors must keep pending changes temporary until Apply/Save/Confirm and allow the user to leave without applying.
- Before reusing or changing a Svelte component's call site, read at least its first 50 lines, or the whole file if shorter, and follow any local usage instructions.
- Bound work in reactive paths and event handlers. Avoid repeated persistence writes, unnecessary updates, or expensive list derivations during drag-over events.
- Changed UI flows must contain failures, display useful errors, and preserve safe recovery controls. Do not infer or replay a native operation's outcome after an error. For long-running operations, provide truthful progress and explicit success, failure, or cancellation outcomes without importing an unrelated Activity/History subsystem.

### Archive And Original-File Safety

These rules apply when working on archive creation or source cleanup; they do not authorize adding new filesystem operations.

- Create archives under unique temporary names, verify them before publication, and handle destination conflicts without silently overwriting existing files.
- Before moving, recycling, or deleting an original, require archive-entry validation and SHA-256 verification of extracted content. A successful compressor exit code alone is insufficient.
- Preserve file identity and change checks across hashing, compression, archive publication/reuse, and original cleanup. On uncertainty or verification failure, retain the original and report a controlled error.
- Preserve safeguards for long paths, Unicode, UNC paths, reparse points, alternate data streams, and explicitly allowed cloud-file metadata. An exception for known Dropbox metadata must not permit discarding unknown streams.
- Clean up only temporary files, processes, handles, and mappings owned by the operation, on both success and failure. Never remove another process's resources.
- Preserve durable recovery journals and captured files across interruption. Never replay an uncertain Shell handoff automatically or overwrite an existing original during restoration. Recycle Bin restoration returns to staging; the app's validated restoration returns the file to its recorded original path.

### Application Versioning And Documentation

- Do not increment the version for unrelated edits or claim release readiness from static inspection.
- When a version change is requested, keep `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and applicable package metadata in `src-tauri/Cargo.lock` consistent. Preserve historical notes and dates.
- Keep launcher names, window/product labels, and manual instructions consistent when a requested rename or launch change affects them.
- Keep plans and incident notes proportional to this project's size. Do not reference absent guides, invent required directories, or rename/archive documents unless requested.

## Guidelines

- Prefer small, cohesive changes and existing project conventions over new dependencies or infrastructure.
- Prefer existing date/time helpers. If date/time behavior is introduced, consider Temporal only after verifying support in the targeted Tauri webview or an approved existing polyfill; do not assume a Chromium baseline.
- When execution is authorized, choose focused checks appropriate to the change. The existing persistence tests are in `tests/path-storage.test.ts`; available frontend and native commands are documented in `package.json` and `TAURI-PROTOTYPE.md`. A broader GUI check still requires the user's own manual verification.
- In handoffs, state what changed, why, what validation actually occurred, and any material limitation. Provide manual steps when execution or interactive verification was not authorized.
