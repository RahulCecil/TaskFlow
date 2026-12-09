# TaskFlow — Deterministic Local Task Queue (Tauri v2 + Rust + React/TS — Windows Native)

## 1. Architecture & Windows Build Targets
- **Framework:** Tauri v2 (`src-tauri` in Rust + `src` in React 18, TypeScript, Tailwind CSS)
- **Target OS:** Windows 10 / 11 (uses built-in Microsoft Edge WebView2 runtime; zero external dependencies)
- **Installers:** Local native bundles via `npm run tauri build` (`["msi", "nsis"]` outputting `.msi` and `-setup.exe` in `src-tauri\target\release\bundle\`)
- **Storage (100% Local, `%APPDATA%\com.taskflow.app\`):**
  - `tasks.db`: SQLite via `rusqlite` (`features = ["bundled"]`)
  - `weights.json`: JSON config for live scoring weights & thresholds
- **Key Frontend Deps:** `@tauri-apps/api`, `@dnd-kit/core`, `@dnd-kit/sortable`, `@dnd-kit/utilities`, `lucide-react`
- **Key Rust Crates:** `tauri = "2"`, `rusqlite = { version = "0.31", features = ["bundled"] }`, `serde`, `serde_json`, `chrono = { version = "0.4", features = ["serde"] }`, `uuid = { version = "1", features = ["v4"] }`

---

## 2. File Map
```text
taskflow/
├── package.json
├── tailwind.config.js
├── src/
│   ├── main.tsx
│   ├── App.tsx                       # Two-column layout, 30s clock tick, global state
│   ├── types.ts                      # Shared TS interfaces matching Rust structs
│   ├── types.ts                      # (also see src/types.ts for TS mirrors of Rust structs)
│   ├── style.css
│   ├── utils/
│   │   ├── timeFormat.ts             # Strict 24-hour zero-padded HH:mm helpers (locale-independent)
│   │   ├── timeFormat.test.ts        # Vitest unit tests for timeFormat.ts
│   │   └── useClickOutside.ts        # Closes popovers when clicking outside
│   └── components/
│       ├── QuickAddSidebar.tsx       # Left persistent input column
│       ├── DurationPicker.tsx        # HH:mm masked input + click-to-open H/M popover
│       ├── DeadlinePicker.tsx        # Calendar + 24h HH:mm popover + quick presets
│       ├── TaskQueueTable.tsx        # @dnd-kit sortable table, Top-3 label, live-queue divider, score tooltip
│       ├── TagFilterDropdown.tsx     # Queue-header tag filter (AND logic)
│       └── WeightTunerDropdown.tsx   # Header "Weights" dropdown for live weight tuning
├── scripts/
│   └── build-windows.ps1             # npm run build:windows / dev:windows (tests + installers)
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json               # Bundle targets: ["msi", "nsis"], native Windows decorations, CSP
    └── src/
        ├── main.rs
        ├── lib.rs                    # Tauri state init & command registration
        ├── models.rs                 # Task, WeightsConfig, ScoreBreakdown, QueueResponse
        ├── db.rs                     # SQLite init/migrations, CRUD, tags, manual_position updates, weights.json I/O
        └── scorer.rs                 # Deterministic scoring engine + deadline preemption + manual pins
```

---

## 3. Windows Tauri Configuration (`src-tauri/tauri.conf.json`)
Ensure `app.windows` and `bundle` include:
```json
{
  "app": {
    "windows": [
      {
        "title": "TaskFlow",
        "width": 1200,
        "height": 780,
        "minWidth": 960,
        "minHeight": 600,
        "decorations": true,
        "resizable": true
      }
    ]
  },
  "bundle": {
    "active": true,
    "targets": ["msi", "nsis"],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/icon.ico"
    ]
  }
}
```

---

## 4. Data Models & SQLite Schema (`src-tauri/src/models.rs` & `db.rs`)

### SQLite Table (`tasks.db`)
```sql
CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    duration_minutes INTEGER NOT NULL CHECK(duration_minutes > 0),
    urgency INTEGER NOT NULL CHECK(urgency BETWEEN 1 AND 10),
    importance TEXT NOT NULL DEFAULT 'medium' CHECK(importance IN ('high','medium','low')),
    deadline TEXT NULL,              -- ISO-8601 UTC string or NULL
    comments TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',  -- free-text notes, max 500 characters (enforced in code); added by migration
    created_at TEXT NOT NULL,        -- ISO-8601 UTC string
    status TEXT NOT NULL DEFAULT 'active',
    is_top3_locked INTEGER NOT NULL DEFAULT 0,
    manual_position INTEGER NULL     -- 1-based user drag override; NULL = algo-controlled
);

CREATE TABLE IF NOT EXISTS task_tags (
    task_id TEXT NOT NULL,
    tag TEXT NOT NULL,               -- lowercase, trimmed, max 24 chars; max 3 per task (enforced in code)
    PRIMARY KEY (task_id, tag)
);
```

Migrations run on open (`Store::open` in `db.rs`):
- A database without an `importance` column gets it added with `ALTER TABLE ... ADD COLUMN` (default `medium`).
- A legacy database with an `effort` column is migrated by renaming `tasks` to `tasks_legacy`, recreating `tasks` without `effort`, copying all other columns, and dropping the legacy table, all in one transaction.

### Rust Structs (`src-tauri/src/models.rs`)
```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    // Normalized coordinates in [0.0, 1.0] (0.0 = singularity, 1.0 = outer rim)
    pub c_urgency: f64,
    pub c_duration: f64,
    pub c_deadline: f64,
    pub c_importance: f64,
    pub c_age: f64,
    // Weighted axial pulls (w_k * c_k)
    pub pull_urgency: f64,
    pub pull_duration: f64,
    pub pull_deadline: f64,
    pub pull_importance: f64,
    pub pull_age: f64,
    // Euclidean distance to origin (lower = closer to singularity)
    pub radial_distance: f64,
    pub is_congestion_stretched: bool,
    pub is_deadline_critical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub duration_minutes: i32,
    pub urgency: i32,
    pub importance: String,          // "high" | "medium" | "low"; default "medium"
    pub deadline: Option<String>,
    pub comments: String,
    pub tags: Vec<String>,           // up to 5 per task; empty when none
    pub created_at: String,
    pub completed_at: Option<String>, // RFC 3339 UTC; set on complete, null for tasks completed before this column existed
    pub status: String,
    pub is_top3_locked: bool,
    pub manual_position: Option<i32>,
    #[serde(default)]
    pub breakdown: Option<ScoreBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightsConfig {
    pub w_urgency: f64,              // default: 0.36
    pub w_duration: f64,             // default: 0.36 (rewards shorter duration for throughput)
    pub w_deadline: f64,             // default: 0.24
    #[serde(default = "default_w_importance")]
    pub w_importance: f64,           // default: 0.20 (serde default, so older weights.json files still load)
    #[serde(default = "default_w_age")]
    pub w_age: f64,                  // default: 0.15 (anti-stagnation axis)
    #[serde(default = "default_no_deadline_coord")]
    pub no_deadline_coord: f64,      // default: 0.45 (deadline coordinate for tasks without a deadline)
    #[serde(default = "default_deadline_tau_mins")]
    pub deadline_tau_mins: f64,      // default: 720.0 (deadline fall-in scale)
    #[serde(default = "default_age_tau_mins")]
    pub age_tau_mins: f64,           // default: 4320.0 (72h age decay scale)
    pub congestion_minutes: i32,     // default: 480 (8h daily capacity threshold)
    pub critical_buffer_mins: i64,   // default: 60 (buffer before deadline triggers critical override)
}

impl Default for WeightsConfig {
    fn default() -> Self {
        Self {
            w_urgency: 0.36,
            w_duration: 0.36,
            w_deadline: 0.24,
            w_importance: default_w_importance(), // 0.20
            w_age: default_w_age(),               // 0.15
            no_deadline_coord: default_no_deadline_coord(),
            deadline_tau_mins: default_deadline_tau_mins(),
            age_tau_mins: default_age_tau_mins(),
            congestion_minutes: 480,
            critical_buffer_mins: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueResponse {
    pub tasks: Vec<Task>,
    pub total_count: usize,
    pub total_duration_mins: i32,
}
```

`WeightsConfig::validate()` rejects any of the six weights (`w_urgency`, `w_duration`, `w_deadline`, `w_importance`, `w_age`, `no_deadline_coord`) that is not finite or outside `0.0..=1.0`, a `deadline_tau_mins` or `age_tau_mins` that is not finite or not positive, a non-positive `congestion_minutes`, and a negative `critical_buffer_mins`. Both `save_weights` and loading `weights.json` call it.

---

## 5. Deterministic Scoring & Queue Engine (`src-tauri/src/scorer.rs`)

### Algorithm Rules
1. **Queue Statistics:** $D_{\text{total}} = \sum d_i$ over active tasks.
2. **Normalized coordinates ($c_k \in [0, 1]$, $0$ = singularity):**
   - **Urgency:** $c_{\text{urg}} = 1 - \frac{\text{clamp}(u_i, 1, 10) - 1}{9}$
   - **Duration:** $c_{\text{dur}} = \frac{d_i}{d_i + D_{\text{ref}}}$, $D_{\text{ref}} = \max(\text{congestion\_minutes}, 1)$
   - **Importance:** $0.0$ (`high`), $0.5$ (`medium`, also any unrecognized value), $1.0$ (`low`)
   - **Deadline:** Let $s_i = (\text{deadline}_i - \text{now}) - d_i$ in minutes.
     - No deadline (or unparseable): $c_{\text{ddl}} = \text{no\_deadline\_coord}$ (`0.45`)
     - $s_i \le \text{critical\_buffer\_mins}$ (includes overdue): $c_{\text{ddl}} = 0.0$ and `is_deadline_critical = true`
     - Otherwise: $c_{\text{ddl}} = 1 - \exp\left(-\frac{s_i - \text{critical\_buffer\_mins}}{\text{deadline\_tau\_mins}}\right)$
   - **Age:** $a_i = \max(\text{minutes since created\_at}, 0)$, $c_{\text{age}} = \exp\left(-\frac{a_i}{\text{age\_tau\_mins}}\right)$
3. **Weighted pulls and radial distance:** $p_k = w_k c_k$, where $w_{\text{age}} = \text{w\_age}$ (default `0.15`). The duration weight is stretched by $1.25\times$ (capped at $1.0$) when $D_{\text{total}} > \text{congestion\_minutes}$ and $d_i > 90$ and $u_i < 8$ and `!is_deadline_critical` (`is_congestion_stretched = true`).
   $$R_i = \sqrt{p_{\text{urg}}^2 + p_{\text{dur}}^2 + p_{\text{ddl}}^2 + p_{\text{imp}}^2 + p_{\text{age}}^2}$$
   A zero weight collapses that axis's pull to $0$.
4. **Ordering Precedence (Deterministic):** `build_ordered_queue` partitions active tasks into three groups, then builds the list as follows:
   - **Tier 1 — Critical Deadlines:** Tasks with `is_deadline_critical == true` sort by parsed deadline ascending, then `created_at`, then `id`. They are placed first, ahead of every pin, even if manually pinned.
   - **Tier 2 — Dynamic Queue:** All remaining unpinned tasks sort by `radial_distance` ascending (smaller = closer to singularity), then `created_at` ascending, then `id`.
   - **Manual User Pins (`manual_position` is set):** Pinned tasks are inserted into the Tier 1 + Tier 2 list at index `manual_position - 1`, clamped to the range `[critical_count, len]`, so a pin never moves above a critical task. Pins are processed in ascending `manual_position`.
   - **Top 3:** After ordering, `is_top3_locked = (index < 3)` is recomputed for every row and persisted by `get_queue()`. It is a display flag ("Active Focus"), not a lock.

The reference implementation is [scorer.rs](src-tauri/src/scorer.rs) (`score_task` and `build_ordered_queue`). Its unit tests cover radial ordering by urgency, duration and importance, deadline pull and critical buffer, the no-deadline equilibrium, the age axis, the congestion stretch, zero-weight collapse, critical deadlines preempting pins, and importance ordering.

---

## 6. Tauri IPC Commands (`src-tauri/src/lib.rs`)
Expose these `#[tauri::command]` endpoints:
1. `get_queue() -> Result<QueueResponse, String>` — loads `active` tasks + `weights.json`, runs `build_ordered_queue`, persists updated `is_top3_locked` states, returns `QueueResponse`.
2. `add_task(title: String, duration_minutes: i32, urgency: i32, importance: String, deadline: Option<String>, comments: String, tags: Vec<String>) -> Result<QueueResponse, String>` — validation (in `Store::add`):
   - Title is trimmed and must be non-empty; `duration_minutes > 0`; `urgency` in `1..=10`.
   - `importance` must be `high|medium|low`.
   - Tags are normalized (lowercase, trimmed, deduped); empty tags, tags over 24 characters, or more than 5 tags are rejected.
   - `deadline`, if present, must be RFC 3339 and is stored normalized to UTC.
   - The sum of active durations plus the new task must not exceed `i32::MAX`.
   - The task and its `task_tags` rows are inserted in one transaction, and the recalculated `get_queue()` is returned.
2a. `list_tags() -> Result<Vec<String>, String>` — returns all distinct tags in use across tasks, sorted; used for quick-add suggestions and the filter.
3. `complete_task(id: String) -> Result<QueueResponse, String>` — sets `status = 'completed'`, `completed_at` to the current UTC time, `manual_position = NULL`, `is_top3_locked = 0`, returns recalculated `get_queue()`.
4. `delete_task(id: String) -> Result<QueueResponse, String>` — deletes the active task row and its `task_tags` rows in one transaction, returns `get_queue()`. Returns "Task not found" if the id is not an active task.
5. `reorder_task(id: String, new_index: usize) -> Result<QueueResponse, String>` — `new_index` is a 0-based index into the full, unfiltered queue (the UI sends it even when a tag filter is active). It rejects `new_index >= total_count`. The task's `manual_position` becomes `new_index + 1`, and other pins are shifted to keep positions unique. Returns `get_queue()`.
6. `unpin_task(id: String) -> Result<QueueResponse, String>` — sets `manual_position = NULL`, returns `get_queue()`.
7. `reset_all_pins() -> Result<QueueResponse, String>` — sets `manual_position = NULL` for all active tasks, returns `get_queue()`.
8. `get_weights() -> Result<WeightsConfig, String>` & `save_weights(weights: WeightsConfig) -> Result<QueueResponse, String>` — reads/writes `weights.json` and returns recalculated `get_queue()`.
9. `set_importance(id: String, importance: String) -> Result<QueueResponse, String>` — validates `high|medium|low`, updates the active task, returns `get_queue()`.
10. `get_task_notes(id: String) -> Result<String, String>` — returns the `notes` of the active task; "Task not found" otherwise.
11. `save_task_notes(id: String, notes: String) -> Result<(), String>` — rejects notes over 500 characters, updates the `notes` of the active task; "Task not found" otherwise. Does not change the queue.

---

## 7. UI & Component Specifications (`src/`)

### Time Formatting Rule (`src/utils/timeFormat.ts`)
- Always format durations and deadline times using explicit 24-hour zero-padded strings (`String(h).padStart(2, '0') + ':' + String(m).padStart(2, '0')`) rather than `toLocaleTimeString()` so Windows US-English locales never render `AM/PM`.

### Layout (`src/App.tsx`)
- **Theme:** Minimal dark slate UI (`bg-zinc-950 text-zinc-100`, subtle `border-zinc-800` hairlines, tabular numbers `tabular-nums`).
- **Header Bar:** App title, live stats pill (`Tasks: N | Total Time: HH:mm`), `"Reset Order"` button (visible when any task has `manual_position != null`), `TagFilterDropdown` (`Filter` icon), and the **`WeightTunerDropdown`** button labelled "Weights" (`SlidersHorizontal` icon).
- **Error Banner:** Any failed command sets a dismissible `role="alert"` banner under the header with a `×` button (`aria-label="Dismiss error"`).
- **Clock Tick:** `App.tsx` runs `setInterval` every `30_000` ms, updating the clock and calling `invoke("get_queue")`, so deadline pressure and critical-deadline ordering refresh live.
- **Main Split View:**
  - **Left Column (`w-80 shrink-0 border-r border-zinc-800 p-4`):** `QuickAddSidebar` (always visible, zero modals).
  - **Right Column (`flex-1 p-6 overflow-y-auto`):** `TaskQueueTable`.

### Component Details
1. **`QuickAddSidebar.tsx`:**
   - Inputs stacked vertically with `Enter` submit support:
     - **Task Title** (`text`, required)
     - **Expected Duration** (`DurationPicker`: displays placeholder `"HH:mm"`, auto-formats numeric typing `0130 -> 01:30`, clicking opens a popover with `Hours (00–12)` and `Minutes (00, 15, 30, 45 + 00–59)` selector grid)
     - **Deadline** (`DeadlinePicker`: clicking opens a compact monthly calendar grid + 24h `HH:mm` time selector + quick buttons `"Today 17:00"`, `"Tomorrow 09:00"`, `"Clear"`)
     - **Urgency** (`1–10` segmented/slider control, default `5`)
     - **Importance** (clickable Low / Medium / High selector, default `Medium`)
     - **Comments** (`text`, optional)
     - **Tags** (optional, up to 5): type a tag and press `Enter` to add it as a removable chip. Tags are normalized the same way as in the backend. Below the input, up to 8 suggestion chips are shown: existing tags (from `list_tags`) that contain the typed text and are not already added. Clicking one adds it. The input is capped at 24 characters and hides once 5 tags are added.
2. **`TaskQueueTable.tsx`:**
   - Wrapped in `<DndContext collisionDetection={closestCenter} onDragEnd={handleDragEnd}>` and `<SortableContext items={visible.map(t => t.id)} strategy={verticalListSortingStrategy}>`.
   - On `onDragEnd`: optimistically reorder array in React state, then call `invoke("reorder_task", { id: active.id, newIndex })`. `newIndex` is the position in the full, unfiltered queue even while a tag filter is active.
   - **Visual Distinction for Slots 1–3:** A non-interactive `"ACTIVE FOCUS (TOP 3)"` label row is rendered above the first three rows, and a `"LIVE PRIORITY QUEUE"` divider row is rendered above the first visible row at full index `3` or later.
   - **Row Columns:**
     - Drag Handle (`GripVertical`) + Slot `#` + Pin icon (if `manual_position !== null`, clicking calls `unpin_task`) + red `Flame` badge if `breakdown.is_deadline_critical`
     - **Title & Comments** (title is a button that opens `TaskNotesDialog`; comments shown in muted `text-xs text-zinc-400`; tags shown as small chips below)
       - `TaskNotesDialog` is a modal that loads notes via `get_task_notes`, shows them in a textarea capped at 500 characters with a counter, and has only **Save** (`save_task_notes`, then closes) and **Cancel** (closes) as exit paths. Escape and backdrop clicks do not close it. Save is disabled until notes have loaded, so a failed load cannot overwrite stored notes.
     - **Duration** (`HH:mm`)
     - **Urgency** (`X/10`)
     - **Importance** (clickable badge `High` / `Medium` / `Low`; each click cycles High → Medium → Low → High via `set_importance`)
     - **Deadline** (relative countdown e.g. `"in 2h 15m"` or `"OVERDUE"`, highlighted red if critical)
     - **Radius** (`breakdown.radial_distance.toFixed(3)`, lower = closer to singularity; a native `title` tooltip lists the radial distance, and each axis's pull and coordinate, plus a congestion-stretch line when active)
     - **Actions:** Complete (`CheckCircle2`) & Delete (`Trash2`). Delete opens a `ConfirmDialog` ("Delete task?"); the `delete_task` command runs only after the user confirms. Cancel, Escape, or a backdrop click dismisses it without deleting. The completed-tasks history uses the same confirmation before `delete_completed_task`.
   - **Tag Filter:** A `Filter` icon button at the top right of the "Task queue" section header opens `TagFilterDropdown`. It lists the tags present on tasks in the current queue as chips; clicking a chip toggles it on or off. Select AND (the default) to match every active tag or OR to match any active tag. The icon shows the number of active tags, and a `Clear` button resets them. When no task matches, the table shows "No tasks match the selected tags."
3. **`WeightTunerDropdown.tsx`:**
   - Popover with range sliders (`0.00` to `1.00`, step `0.05`) for `w_urgency`, `w_duration`, `w_deadline`, and `w_importance`, a numeric input for `congestion_minutes`, and a `"Reset Defaults"` button. `critical_buffer_mins` and the background fields (`w_age`, `no_deadline_coord`, `deadline_tau_mins`, `age_tau_mins`) have no UI control; they are only read from and written to `weights.json`.
   - Changes are debounced (`150ms`) into `invoke("save_weights")`. The backend returns the recalculated queue, so the whole queue reorders, not only lower slots.
   - "Reset Defaults" writes the UI defaults (`w_importance: 0.20`, matching Rust) over the current weights object, so background fields are preserved.
---

## 8. Windows Build & Verification Commands (PowerShell)
Run from the repository root. The single supported build entry point is `scripts/build-windows.ps1`, exposed through npm:
```powershell
# Install dependencies, build the frontend, run frontend and Rust tests,
# then produce MSI and NSIS installers
npm run build:windows

# Same checks, then launch the app in development mode (tauri dev)
npm run dev:windows

# Frontend unit tests only (vitest)
npm test

# Rust unit tests only (run from src-tauri\)
cargo test --release

# Installers are written to:
#   src-tauri\target\release\bundle\msi\
#   src-tauri\target\release\bundle\nsis\
```
The script checks that `node`, `npm.cmd`, and `cargo` are on `PATH` (adding `%USERPROFILE%\.cargo\bin` and the Node.js install directory first) and fails fast if one is missing. It runs `npm ci`, `npm run build`, `npm test`, and `cargo test --release`, then `npm run tauri build`.
