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

## The Math

Instead of adding up static points, TaskFlow maps every active task into a multi-dimensional priority space where the **origin represents immediate execution**—the singularity at the top of your queue.

- **Five Dimensions of Priority:** Each task is positioned across five normalized axes: **urgency**, **duration**, **deadline proximity**, **importance**, and **dwell time** (how long a task has been waiting).
- **Radial Ordering:** The queue is ordered by each task's weighted Euclidean distance to the origin. The smaller the radius, the closer the task is to the top.
- **Gravitational Deadlines:** As a task's deadline approaches, its pull toward the origin accelerates non-linearly. Tasks without a deadline sit at an intermediate equilibrium, letting their other attributes decide when they rise.
- **Dynamic Balance & Zero Stagnation:** Your **Weights** sliders stretch or compress individual dimensions in real time, while queue congestion subtly favors shorter tasks to clear bottlenecks—and dwell time ensures older tasks steadily spiral inward so nothing stays stuck forever.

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
