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
- **Focused Tag Filtering:** Add up to five lowercase tags per task and use the **Filter** button in the queue header to match all (AND) or any (OR) selected tags.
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
Tasks and settings are stored locally in your OS app data directory as `tasks.db` (SQLite) and `weights.json`:
- **Windows:** `%APPDATA%\com.taskflow.desktop\`
- **macOS:** `~/Library/Application Support/com.taskflow.desktop/`
- **Linux:** `~/.local/share/com.taskflow.desktop/`
- Removing a task deletes it and its tags.
- Completing a task keeps it in the database with `completed` status and records its completion time in `completed_at`. The completed tasks history lists the most recently completed tasks first.

### Requirements
Common to all platforms:
- Node.js 22.12 or newer
- Rust (stable toolchain)

Platform-specific prerequisites:
- **Windows:** Windows 10/11 with Microsoft Edge WebView2, Rust MSVC target, and Visual Studio C++ Build Tools with the Windows SDK *(the first build also downloads WiX and NSIS)*.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Debian/Ubuntu):** Tauri WebKitGTK & packaging libraries (`libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`).

### Build & Development

Run the commands below from the repository root on your target OS. Each build script installs npm dependencies (`npm ci`), builds the frontend, runs the frontend tests (`npm test`) and Rust tests (`cargo test --release` in `src-tauri`), and packages native bundles under `src-tauri/target/release/bundle/`.

#### Windows
In PowerShell (or from WSL):
```powershell
npm run build:windows   # tests + builds .msi and .exe (NSIS) installers
npm run dev:windows     # runs dev mode, then builds fresh installers on exit
```
- **Output:** `src-tauri\target\release\bundle\msi\` and `src-tauri\target\release\bundle\nsis\`
- **WSL note:** A Windows checkout supports hot reload normally; a WSL invocation runs from a snapshot, so changes in WSL require restarting the development session.

#### macOS
In Terminal:
```bash
npm run build:macos     # tests + builds .app and .dmg bundles
npm run dev:macos       # runs dev mode, then builds fresh bundles on exit
```
- **Output:** `src-tauri/target/release/bundle/macos/` (`.app`) and `src-tauri/target/release/bundle/dmg/` (`.dmg`)

#### Linux
In a shell:
```bash
npm run build:linux     # tests + builds .deb, .rpm, and .AppImage bundles
npm run dev:linux       # runs dev mode, then builds fresh bundles on exit
```
- **Output:** `src-tauri/target/release/bundle/deb/`, `rpm/`, and `appimage/`

#### Direct Tauri Commands (Any OS)
If you already ran `npm ci` and want to invoke Tauri directly without running the full test/packaging script:
```bash
npm run tauri dev       # start development app with hot reload
npm run tauri build     # build native bundles for the current OS
```
