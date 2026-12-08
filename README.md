# TaskFlow

**TaskFlow** is a smart, local-first task queue designed to keep you in your best working flow. With a lightweight Math Engine doing a bit of clever geometry, it prioritizes your work for you—**no fancy AI backends, just simple mathematics inspired by nature.**

Your tasks live as dynamic objects in an information space and naturally fall toward your **"now."**

> *This Math Engine is inspired by Black Hole Physics and is a mini version of a much more complex high-concurrency queue engine I am still working on.*

The best part? **You can play with the fabric of the space your tasks live in.** The **Weights** sliders in the UI let you warp that space in real time—stretching or compressing dimensions to change the physics of your queue. Experiment, have fun, and unleash your best flow.

---

## Why TaskFlow?

- **Active Focus (Top 3):** The top three rows are highlighted as your immediate focus so you always know what matters next.
- **Smart Deadline Guardrails:** Tasks whose deadline is critical (within their duration plus a configurable buffer) automatically jump to the top—even ahead of pinned tasks—so nothing important slips through the cracks.
- **Quick Wins & Momentum:** When your queue gets congested, TaskFlow subtly favors shorter tasks to clear bottlenecks without starving larger deep-work tasks.
- **Human-in-the-Loop Pins:** Drag any row to pin it at a specific position, click its pin to release it, or hit **Reset Order** to clear all pins and let the physics take over.
- **Focused Tag Filtering:** Add up to three lowercase tags per task and use the **Filter** button in the queue header to narrow your view to tasks matching all selected tags.
- **Live Space Warping:** Open the **Weights** dropdown in the header to tune urgency, duration, deadline, and importance pulls live.

---

## The Math Behind the Flow

Instead of adding up static points, TaskFlow maps every active task into a multi-dimensional priority space where the **origin represents immediate execution**—the singularity at the top of your queue.

- **Five Dimensions of Priority:** Each task is positioned across five normalized axes: **urgency**, **duration**, **deadline proximity**, **importance**, and **dwell time** (how long a task has been waiting).
- **Radial Ordering:** The queue is ordered by each task's weighted Euclidean distance to the origin. The smaller the radius, the closer the task is to your "now."
- **Gravitational Deadlines:** As a task's deadline approaches, its pull toward the origin accelerates non-linearly. Tasks without a deadline sit at an intermediate equilibrium, letting their other attributes decide when they rise.
- **Zero Stagnation:** Dwell time ensures older tasks steadily spiral inward so nothing stays stuck at the bottom forever.

---

## Technical Details

### Local Storage
Tasks and settings are stored locally in `%APPDATA%\com.taskflow.app\` as `tasks.db` (SQLite) and `weights.json`.
- Removing a task deletes it and its tags.
- Completing a task keeps it in the database with `completed` status and records its completion time in `completed_at`. The completed tasks history lists the most recently completed tasks first.

### Requirements
- Windows 10/11 with Microsoft Edge WebView2
- Node.js 22.12 or newer
- Rust with the MSVC target
- Visual Studio C++ Build Tools with the Windows SDK

*(The first installer build also downloads Tauri's WiX and NSIS build tools.)*

### Build & Development
In PowerShell, from a Windows checkout:

```powershell
npm run build:windows
```

This script installs npm dependencies (`npm ci`), builds the frontend, runs the frontend tests (`npm test`) and Rust tests (`cargo test --release` in `src-tauri`), then builds both MSI and NSIS installers under `src-tauri\target\release\bundle\`. It also works when called from WSL, using a Windows-local build directory before copying installers back to the repo.

- **Development mode:** Run `npm run dev:windows` to open the development app (when that session exits cleanly, the script builds fresh installers).
- **Direct Windows build:** `npm run tauri build` also produces both installers.
- **WSL note:** A Windows checkout supports hot reload normally; a WSL invocation runs from a snapshot, so changes in WSL require restarting the development session.
