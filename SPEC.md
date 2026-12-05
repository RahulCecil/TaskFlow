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
│   ├── utils/
│   │   └── timeFormat.ts             # Strict 24-hour zero-padded HH:mm helpers (locale-independent)
│   └── components/
│       ├── QuickAddSidebar.tsx       # Left persistent input column
│       ├── DurationPicker.tsx        # HH:mm masked input + click-to-open H/M popover
│       ├── DeadlinePicker.tsx        # Calendar + 24h HH:mm popover + quick presets
│       ├── TaskQueueTable.tsx        # @dnd-kit sortable table, Top-3 divider, score tooltip
│       └── WeightTunerDropdown.tsx   # Top-right corner dropdown for live weight tuning
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json               # Bundle targets: ["msi", "nsis"], native Windows decorations
    └── src/
        ├── main.rs
        ├── lib.rs                    # Tauri state init & command registration
        ├── models.rs                 # Task, WeightsConfig, ScoreBreakdown, QueueResponse
        ├── db.rs                     # SQLite init, CRUD, manual_position updates, weights.json I/O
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
    created_at TEXT NOT NULL,        -- ISO-8601 UTC string
    status TEXT NOT NULL DEFAULT 'active',
    is_top3_locked INTEGER NOT NULL DEFAULT 0,
    manual_position INTEGER NULL     -- 1-based user drag override; NULL = algo-controlled
);

CREATE TABLE IF NOT EXISTS task_tags (
    task_id TEXT NOT NULL REFERENCES tasks(id),
    tag TEXT NOT NULL,               -- lowercase, trimmed, max 24 chars; max 3 per task
    PRIMARY KEY (task_id, tag)
);
```

Legacy databases with an `effort` column are migrated on open by rebuilding `tasks` without it, copying all other columns.

### Rust Structs (`src-tauri/src/models.rs`)
```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub urgency_pts: f64,
    pub duration_pts: f64,
    pub deadline_pts: f64,
    pub importance_pts: f64,
    pub congestion_adj: f64,
    pub total_score: f64,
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
    pub tags: Vec<String>,           // up to 3 per task; empty when none
    pub created_at: String,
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
    pub w_importance: f64,           // default: 0.24 (serde default, so older weights.json files still load)
    pub congestion_minutes: i32,     // default: 480 (8h daily capacity threshold)
    pub critical_buffer_mins: i64,   // default: 60 (buffer before deadline triggers Top-3 override)
}

impl Default for WeightsConfig {
    fn default() -> Self {
        Self {
            w_urgency: 0.36,
            w_duration: 0.36,
            w_deadline: 0.24,
            w_importance: 0.24,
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

---

## 5. Deterministic Scoring & Queue Engine (`src-tauri/src/scorer.rs`)

### Algorithm Rules
1. **Running Queue Statistics:** Compute $N$ (`active` count), $D_{\text{total}} = \sum d_i$.
2. **Normalized Component Scores ($[0, 100]$):**
   - **Urgency:** $\hat{U}_i = \frac{u_i}{10} \times 100$
   - **Throughput Duration Bias:** $\hat{D}_i = \left(1.0 - \frac{d_i}{\max(D_{\text{total}}, 1)}\right) \times 100$ (if $N=1$, $\hat{D}_i = 50.0$)
   - **Real-Time Deadline Pressure:** Let $\Delta t = (\text{deadline}_i - \text{now})$ in minutes:
     - No deadline: $\hat{T}_i = 0$
     - Overdue or $\Delta t \le d_i + \text{critical\_buffer\_mins}$: $\hat{T}_i = 100.0$ and `is_deadline_critical = true`
     - Otherwise: $\hat{T}_i = 100.0 \times \exp\left(-\frac{\Delta t - d_i}{720.0}\right)$ (ramps sharply within 12h)
   - **Congestion Modifier:** If $D_{\text{total}} > \text{congestion\_minutes}$ and $d_i > 90$ and $u_i < 8$ and `!is_deadline_critical`, apply `-15.0` penalty so smaller tasks clear bottlenecks first.
   - **Importance:** $\hat{I}_i = 100$ (`high`), $50$ (`medium`), $0$ (`low`), weighted by `w_importance`.
3. **Ordering Precedence (Deterministic):**
   - **Tier 1 — Critical Deadlines:** Active tasks with `is_deadline_critical == true` sort first by earliest `deadline ASC`, preempting Slots 1–3 even if manually pinned.
   - **Tier 2 — Manual User Pins (`manual_position.is_some()`):** Placed at their target 1-based slot index (clamped to `1..=N`). Dragging a task into Slots 1–3 sets `manual_position = Some(target_idx)` and `is_top3_locked = true`.
   - **Tier 3 — Live Dynamic Queue:** All remaining unpinned tasks sort by `total_score DESC`, tie-broken by `created_at ASC`. There is no FIFO lock; `is_top3_locked` is recomputed as "currently in Slots 1–3" on every queue build.

```rust
use chrono::{DateTime, Utc};
use crate::models::{ScoreBreakdown, Task, WeightsConfig};

pub fn score_task(
    task: &Task,
    now: DateTime<Utc>,
    total_count: usize,
    total_duration: i32,
    w: &WeightsConfig,
) -> ScoreBreakdown {
    let u_norm = (task.urgency as f64 / 10.0) * 100.0;
    let d_norm = if total_count <= 1 {
        50.0
    } else {
        (1.0 - (task.duration_minutes as f64 / total_duration.max(1) as f64)) * 100.0
    };

    let (t_norm, is_critical) = match &task.deadline {
        Some(dl_str) => match DateTime::parse_from_rfc3339(dl_str) {
            Ok(dl) => {
                let mins_left = (dl.with_timezone(&Utc) - now).num_minutes();
                let required = task.duration_minutes as i64 + w.critical_buffer_mins;
                if mins_left <= required {
                    (100.0, true)
                } else {
                    let slack = (mins_left - task.duration_minutes as i64).max(0) as f64;
                    (100.0 * (-slack / 720.0).exp(), false)
                }
            }
            Err(_) => (0.0, false),
        },
        None => (0.0, false),
    };

    let congestion_adj = if total_duration > w.congestion_minutes
        && task.duration_minutes > 90
        && task.urgency < 8
        && !is_critical
    {
        -15.0
    } else {
        0.0
    };

    let urgency_pts = w.w_urgency * u_norm;
    let duration_pts = w.w_duration * d_norm;
    let deadline_pts = w.w_deadline * t_norm;
    let total_score = (urgency_pts + duration_pts + deadline_pts + congestion_adj).max(0.0);

    ScoreBreakdown {
        urgency_pts,
        duration_pts,
        deadline_pts,
        congestion_adj,
        total_score,
        is_deadline_critical: is_critical,
    }
}

pub fn build_ordered_queue(mut active_tasks: Vec<Task>, w: &WeightsConfig) -> Vec<Task> {
    let now = Utc::now();
    let n = active_tasks.len();
    let total_duration: i32 = active_tasks.iter().map(|t| t.duration_minutes).sum();

    for t in &mut active_tasks {
        t.breakdown = Some(score_task(t, now, n, total_duration, w));
    }

    let mut critical: Vec<Task> = Vec::new();
    let mut manual: Vec<Task> = Vec::new();
    let mut dynamic: Vec<Task> = Vec::new();

    for t in active_tasks {
        let is_crit = t.breakdown.as_ref().map(|b| b.is_deadline_critical).unwrap_or(false);
        if is_crit {
            critical.push(t);
        } else if t.manual_position.is_some() {
            manual.push(t);
        } else {
            dynamic.push(t);
        }
    }

    critical.sort_by(|a, b| a.deadline.cmp(&b.deadline));
    manual.sort_by_key(|t| t.manual_position.unwrap_or(i32::MAX));
    dynamic.sort_by(|a, b| {
        let sa = a.breakdown.as_ref().map(|x| x.total_score).unwrap_or(0.0);
        let sb = b.breakdown.as_ref().map(|x| x.total_score).unwrap_or(0.0);
        sb.partial_cmp(&sa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.created_at.cmp(&b.created_at))
    });

    let mut stream: Vec<Task> = Vec::new();
    stream.extend(critical);
    stream.extend(dynamic);

    let mut result = stream;
    for pinned in manual {
        let idx = (pinned.manual_position.unwrap_or(1) - 1).max(0) as usize;
        let insert_at = idx.min(result.len());
        result.insert(insert_at, pinned);
    }

    for (idx, task) in result.iter_mut().enumerate() {
        task.is_top3_locked = idx < 3;
    }

    result
}
```

---

## 6. Tauri IPC Commands (`src-tauri/src/lib.rs`)
Expose these `#[tauri::command]` endpoints:
1. `get_queue() -> Result<QueueResponse, String>` — loads `active` tasks + `weights.json`, runs `build_ordered_queue`, persists updated `is_top3_locked` states, returns `QueueResponse`.
2. `add_task(title: String, duration_minutes: i32, urgency: i32, importance: String, deadline: Option<String>, comments: String, tags: Vec<String>) -> Result<QueueResponse, String>` — validates importance and tags (normalizes to lowercase/trimmed, dedupes, rejects empty, >24 chars, or >3 tags), inserts the task and its `task_tags` rows in one transaction, returns recalculated `get_queue()`.
2a. `list_tags() -> Result<Vec<String>, String>` — returns all distinct tags in use across tasks, sorted; used for quick-add suggestions and the filter.
3. `complete_task(id: String) -> Result<QueueResponse, String>` — sets `status = 'completed'`, `manual_position = NULL`, `is_top3_locked = 0`, returns recalculated `get_queue()`.
4. `delete_task(id: String) -> Result<QueueResponse, String>` — deletes row, returns `get_queue()`.
5. `reorder_task(id: String, new_index: usize) -> Result<QueueResponse, String>` — sets `manual_position = Some((new_index + 1) as i32)` on `id` and shifts conflicting `manual_position` values cleanly, returns `get_queue()`.
6. `unpin_task(id: String) -> Result<QueueResponse, String>` — sets `manual_position = NULL`, returns `get_queue()`.
7. `reset_all_pins() -> Result<QueueResponse, String>` — sets `manual_position = NULL` for all active tasks, returns `get_queue()`.
8. `get_weights() -> Result<WeightsConfig, String>` & `save_weights(weights: WeightsConfig) -> Result<QueueResponse, String>` — reads/writes `weights.json` and returns recalculated `get_queue()`.
9. `set_importance(id: String, importance: String) -> Result<QueueResponse, String>` — validates `high|medium|low`, updates the active task, returns `get_queue()`.

---

## 7. UI & Component Specifications (`src/`)

### Time Formatting Rule (`src/utils/timeFormat.ts`)
- Always format durations and deadline times using explicit 24-hour zero-padded strings (`String(h).padStart(2, '0') + ':' + String(m).padStart(2, '0')`) rather than `toLocaleTimeString()` so Windows US-English locales never render `AM/PM`.

### Layout (`src/App.tsx`)
- **Theme:** Minimal dark slate UI (`bg-zinc-950 text-zinc-100`, subtle `border-zinc-800` hairlines, tabular numbers `tabular-nums`).
- **Header Bar:** App title, live stats pill (`Tasks: N | Total Time: HH:mm`), `"Reset Order"` button (visible when any task has `manual_position != null`), and top-right **`WeightTunerDropdown`** button (`SlidersHorizontal` icon).
- **Clock Tick:** `useEffect` calling `invoke("get_queue")` every `30_000` ms so system clock deadline pressure and Top-3 critical overrides update live.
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
     - **Tags** (optional, up to 3): type a tag and press `Enter` to add it as a removable chip; below the input, suggestion chips show tags already used on any task (`list_tags`), and clicking one adds it. Input is capped at 24 characters. The field hides once 3 tags are added.
2. **`TaskQueueTable.tsx`:**
   - Wrapped in `<DndContext collisionDetection={closestCenter} onDragEnd={handleDragEnd}>` and `<SortableContext items={visible.map(t => t.id)} strategy={verticalListSortingStrategy}>`.
   - On `onDragEnd`: optimistically reorder array in React state, then call `invoke("reorder_task", { id: active.id, newIndex })`. `newIndex` is the position in the full, unfiltered queue even while a tag filter is active.
   - **Visual Distinction for Slots 1–3:** Render a subtle `"ACTIVE FOCUS (TOP 3)"` header badge over rows `0..2` and a thin horizontal divider `"LIVE PRIORITY QUEUE"` before the first visible row at full index `3` or later.
   - **Row Columns:**
     - Drag Handle (`GripVertical`) + Slot `#` + Pin icon (if `manual_position !== null`, clicking calls `unpin_task`) + red `Flame` badge if `breakdown.is_deadline_critical`
     - **Title & Comments** (comments shown in muted `text-xs text-zinc-400`; tags shown as small chips below)
     - **Duration** (`HH:mm`)
     - **Urgency** (`X/10`)
     - **Importance** (clickable badge `High` / `Medium` / `Low`; each click cycles High → Medium → Low → High via `set_importance`)
     - **Deadline** (relative countdown e.g. `"in 2h 15m"` or `"OVERDUE"`, highlighted red if critical)
     - **Score** (`breakdown.total_score.toFixed(1)` with hover popover showing `Urgency`, `Duration`, `Deadline`, `Importance`, and `Congestion` point breakdown)
     - **Actions:** Complete (`CheckCircle2`) & Delete (`Trash2`)
   - **Tag Filter:** A `Filter` icon button at the top right of the "Task queue" section header opens `TagFilterDropdown`. It lists the tags present on tasks in the current queue as chips; clicking a chip toggles it on or off. Multiple active tags use AND logic (a task must have every active tag). The icon shows the number of active tags, and a `Clear` button resets them. When no task matches, the table shows "No tasks match the selected tags."
3. **`WeightTunerDropdown.tsx`:**
   - Anchored top-right popover with range sliders (`0.00` to `1.00`, step `0.05`) for `w_urgency`, `w_duration`, `w_deadline`, `w_importance`, numeric input for `congestion_minutes`, and a `"Reset Defaults"` button. Changes debounce (`150ms`) into `invoke("save_weights")`, live-reordering Slots 4+ immediately.
---

## 8. Windows Build & Verification Commands (PowerShell)
```powershell
# 1. Scaffold & install dependencies
npm create tauri-app@latest taskflow -- --template react-ts
cd taskflow
npm install @dnd-kit/core @dnd-kit/sortable @dnd-kit/utilities lucide-react
npm install -D tailwindcss postcss autoprefixer
npx tailwindcss init -p

# 2. Run in development with hot-reload
npm run tauri dev

# 3. Build native Windows installers (.msi and -setup.exe)
# Outputs to: src-tauri\target\release\bundle\msi\ and src-tauri\target\release\bundle\nsis\
npm run tauri build
```