# TaskFlow

TaskFlow is a local Windows task queue. It scores active tasks using urgency,
duration, deadlines, importance and congestion. Tasks whose deadline is critical
(within the duration plus a configurable buffer) move to the top, ahead of
pinned tasks. Drag a row to pin it at that position, click its pin to release it,
or use **Reset Order** to clear all pins. The top three rows are labelled
**Active Focus (Top 3)**.

Each task can have up to three lowercase tags, and the **Filter** button in the
queue header narrows the list to tasks that have all selected tags. The
**Weights** dropdown in the header tunes the scoring weights live.

Tasks and settings are stored locally in `%APPDATA%\com.taskflow.app\` as
`tasks.db` and `weights.json`. Removing a task deletes it and its tags; completing
a task keeps it in the database with completed status.

## Requirements

Windows 10/11, Microsoft Edge WebView2, Node.js 22.12 or newer, Rust with the
MSVC target, and Visual Studio C++ Build Tools with the Windows SDK. The first
installer build also downloads Tauri's WiX and NSIS build tools.

## Build and development

In PowerShell, from a Windows checkout:

```powershell
npm run build:windows
```

The script installs npm dependencies (`npm ci`), builds the frontend, runs the
frontend tests (`npm test`) and the Rust tests (`cargo test --release` in
`src-tauri`), then builds both MSI and NSIS installers under
`src-tauri\target\release\bundle\`. It also works when called from WSL, using
a Windows-local build directory before copying installers back to the repo.
Run `npm run dev:windows` to open the development app; when that session exits
successfully, the script builds fresh installers. For a direct Windows build,
`npm run tauri build` also produces both installers. A development server
alone does not generate an installer. A Windows checkout supports hot reload
normally; a WSL invocation runs from a snapshot, so changes in WSL require
restarting the development session.
