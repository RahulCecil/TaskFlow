# TaskFlow

TaskFlow is a local Windows task queue. It scores active tasks using urgency,
duration, deadlines, importance and congestion. Critical deadlines preempt pinned
and locked tasks. The first three slots are FIFO-locked; drag a row to pin it,
click its pin to release it, or use **Reset Order** to clear all pins.

Tasks and settings are stored locally in `%APPDATA%\com.taskflow.app\` as
`tasks.db` and `weights.json`. Removing a task deletes it; completing a task
keeps it in the database with completed status.

## Requirements

Windows 10/11, Microsoft Edge WebView2, Node.js 22.12 or newer, Rust with the
MSVC target, and Visual Studio C++ Build Tools with the Windows SDK. The first
installer build also downloads Tauri's WiX and NSIS build tools.

## Build and development

In PowerShell, from a Windows checkout:

```powershell
npm ci
npm test
npm run build:windows
```

The script runs the Rust tests and builds both MSI and NSIS installers under
`src-tauri\target\release\bundle\`. It also works when called from WSL, using
a Windows-local build directory before copying installers back to the repo.
Run `npm run dev:windows` to open the development app; when that session exits
successfully, the script builds fresh installers. For a direct Windows build,
`npm run tauri build` also produces both installers. A development server
alone does not generate an installer. A Windows checkout supports hot reload
normally; a WSL invocation runs from a snapshot, so changes in WSL require
restarting the development session.
