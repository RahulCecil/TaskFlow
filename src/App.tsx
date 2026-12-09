import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { arrayMove } from "@dnd-kit/sortable";
import { ArrowLeft, History } from "lucide-react";
import QuickAddSidebar, { type NewTask } from "./components/QuickAddSidebar";
import TaskQueueTable from "./components/TaskQueueTable";
import CompletedTasksTable from "./components/CompletedTasksTable";
import ConfirmDialog from "./components/ConfirmDialog";
import TagFilterDropdown from "./components/TagFilterDropdown";
import WeightTunerDropdown from "./components/WeightTunerDropdown";
import type { QueueResponse, TagFilterMode, Task, WeightsConfig } from "./types";
import { formatTotalDuration } from "./utils/timeFormat";

const empty: QueueResponse = { tasks: [], total_count: 0, total_duration_mins: 0 };
const SIDEBAR_DEFAULT_WIDTH = 410;
const SIDEBAR_MIN_WIDTH = 240;
const SECTION_MIN_WIDTH = 480;

export default function App() {
  const [sidebarWidth, setSidebarWidth] = useState(SIDEBAR_DEFAULT_WIDTH);
  const [queue, setQueue] = useState(empty);
  const [weights, setWeights] = useState<WeightsConfig | null>(null);
  const [knownTags, setKnownTags] = useState<string[]>([]);
  const [activeTags, setActiveTags] = useState<string[]>([]);
  const [tagFilterMode, setTagFilterMode] = useState<TagFilterMode>("and");
  const [error, setError] = useState("");
  const [now, setNow] = useState(Date.now());
  const [showHistory, setShowHistory] = useState(false);
  const [completedTasks, setCompletedTasks] = useState<Task[]>([]);
  const [pendingDelete, setPendingDelete] = useState<{ title: string; onConfirm: () => void } | null>(null);
  const pending = useRef<Promise<void>>(Promise.resolve());

  const refreshTags = useCallback(() => {
    invoke<string[]>("list_tags").then(setKnownTags).catch(e => setError(String(e)));
  }, []);

  const run = useCallback((command: string, args?: Record<string, unknown>): Promise<boolean> => {
    const operation = pending.current.then(async () => {
      try {
        const response = await invoke<QueueResponse>(command, args);
        setQueue(response);
        setError("");
        return true;
      } catch (e) {
        setError(String(e));
        if (command === "reorder_task") {
          try { setQueue(await invoke<QueueResponse>("get_queue")); }
          catch (refreshError) { setError(`${String(e)}; could not refresh: ${String(refreshError)}`); }
        }
        return false;
      }
    });
    pending.current = operation.then(() => undefined);
    return operation;
  }, []);

  useEffect(() => {
    void run("get_queue");
    refreshTags();
    invoke<WeightsConfig>("get_weights").then(setWeights).catch(e => setError(String(e)));
    const timer = setInterval(() => { setNow(Date.now()); void run("get_queue"); }, 30_000);
    return () => clearInterval(timer);
  }, [run, refreshTags]);

  const queueTags = [...new Set(queue.tasks.flatMap(t => t.tags))].sort();
  const filterTags = activeTags.filter(tag => queueTags.includes(tag));

  function toggleTag(tag: string) {
    setActiveTags(current => current.includes(tag) ? current.filter(t => t !== tag) : [...current, tag]);
  }

  async function addTask(task: NewTask) {
    const added = await run("add_task", { ...task });
    if (added) refreshTags();
    return added;
  }

  function reorder(id: string, index: number) {
    setQueue(current => {
      const old = current.tasks.findIndex(t => t.id === id);
      return old < 0 ? current : { ...current, tasks: arrayMove(current.tasks, old, index) };
    });
    void run("reorder_task", { id, newIndex: index });
  }
  function saveWeights(next: WeightsConfig) {
    void run("save_weights", { weights: next });
  }
  async function toggleHistory() {
    const next = !showHistory;
    setShowHistory(next);
    if (next) {
      try {
        setCompletedTasks(await invoke<Task[]>("get_completed_tasks"));
        setError("");
      } catch (e) {
        setError(String(e));
      }
    }
  }
  async function deleteCompletedTask(id: string) {
    try {
      setCompletedTasks(await invoke<Task[]>("delete_completed_task", { id }));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }
  function confirmDelete(title: string | undefined, onConfirm: () => void) {
    setPendingDelete({ title: title ?? "this task", onConfirm });
  }
  function queueAction(command: string, id: string) {
    if (command === "delete_task") {
      confirmDelete(queue.tasks.find(t => t.id === id)?.title, () => void run(command, { id }));
    } else {
      void run(command, { id });
    }
  }
  function startSidebarResize(e: React.PointerEvent<HTMLDivElement>) {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = sidebarWidth;
    const maxWidth = Math.max(SIDEBAR_MIN_WIDTH, window.innerWidth - SECTION_MIN_WIDTH);
    const onMove = (event: PointerEvent) => {
      const next = startWidth + event.clientX - startX;
      setSidebarWidth(Math.min(maxWidth, Math.max(SIDEBAR_MIN_WIDTH, next)));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      document.body.style.cursor = "";
    };
    document.body.style.cursor = "col-resize";
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }

  return <div className="flex h-screen min-w-[960px] flex-col bg-zinc-950 text-zinc-100 tabular-nums">
    <header className="flex h-16 shrink-0 items-center gap-5 border-b border-zinc-800 px-6">
      <h1 className="text-lg font-semibold tracking-tight">TaskFlow</h1>
      <div className="rounded-full border border-zinc-800 bg-zinc-900 px-4 py-1.5 text-xs text-zinc-400">
        Tasks: <span className="text-zinc-100">{queue.total_count}</span> <span className="mx-2 text-zinc-700">|</span>
        Total Time: <span className="text-zinc-100">{formatTotalDuration(queue.total_duration_mins)}</span>
      </div>
      <div className="ml-auto flex items-center gap-2">
        {!showHistory && queue.tasks.some(t => t.manual_position !== null) && <button className="button" onClick={() => void run("reset_all_pins")}>Reset Order</button>}
        <button
          type="button"
          className={`icon-button ${showHistory ? "text-ubuntu-400" : ""}`}
          aria-label="Toggle completed tasks history"
          aria-pressed={showHistory}
          title={showHistory ? "Back to task queue" : "Completed tasks history"}
          onClick={() => void toggleHistory()}
        >
          {showHistory ? <ArrowLeft size={18} /> : <History size={18} />}
        </button>
        <WeightTunerDropdown weights={weights} onSave={saveWeights} />
      </div>
    </header>
    {error && <div role="alert" className="flex items-center justify-between border-b border-red-900 bg-red-950 px-6 py-2 text-sm text-red-200">
      <span>{error}</span><button className="ml-4" onClick={() => setError("")} aria-label="Dismiss error">×</button>
    </div>}
    <main className="flex min-h-0 flex-1">
      <aside className="sidebar-scroll shrink-0 overflow-y-auto p-4" style={{ width: sidebarWidth }}><QuickAddSidebar knownTags={knownTags} onAdd={addTask} /></aside>
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize sidebar"
        aria-valuemin={SIDEBAR_MIN_WIDTH}
        aria-valuenow={sidebarWidth}
        className="w-1.5 shrink-0 cursor-col-resize touch-none bg-zinc-800 transition-colors hover:bg-ubuntu-500 active:bg-ubuntu-500"
        onPointerDown={startSidebarResize}
      />
      <section className="min-w-0 flex-1 overflow-auto p-6">
        <div className="mb-5 flex items-start justify-between gap-4">
          {showHistory ? (
            <div><h2 className="font-semibold">Completed tasks</h2><p className="mt-1 text-xs text-zinc-500">History of tasks you have completed.</p></div>
          ) : (
            <>
              <div><h2 className="font-semibold">Task queue</h2><p className="mt-1 text-xs text-zinc-500">Your next actions, prioritized in real time.</p></div>
              <TagFilterDropdown tags={queueTags} activeTags={filterTags} mode={tagFilterMode} onModeChange={setTagFilterMode} onToggle={toggleTag} onClear={() => setActiveTags([])} />
            </>
          )}
        </div>
        {showHistory ? (
          <CompletedTasksTable tasks={completedTasks} onDelete={id => confirmDelete(completedTasks.find(t => t.id === id)?.title, () => void deleteCompletedTask(id))} />
        ) : (
          <TaskQueueTable tasks={queue.tasks} activeTags={filterTags} tagFilterMode={tagFilterMode} knownTags={knownTags} now={now} onReorder={reorder} onAction={queueAction} onImportance={(id, importance) => void run("set_importance", { id, importance })} onUpdate={(id, task) => void run("update_task", { id, ...task })} />
        )}
      </section>
    </main>
    {pendingDelete && (
      <ConfirmDialog
        title="Delete task?"
        message={`"${pendingDelete.title}" will be permanently deleted. This cannot be undone.`}
        confirmLabel="Delete"
        onConfirm={() => {
          const { onConfirm } = pendingDelete;
          setPendingDelete(null);
          onConfirm();
        }}
        onCancel={() => setPendingDelete(null)}
      />
    )}
  </div>;
}

