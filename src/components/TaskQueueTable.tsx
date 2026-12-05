import { DndContext, closestCenter, KeyboardSensor, PointerSensor, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { CheckCircle2, Flame, GripVertical, Lock, Pin, Trash2 } from "lucide-react";
import type { Task } from "../types";
import { formatDuration, relativeDeadline } from "../utils/timeFormat";

interface Props {
  tasks: Task[];
  now: number;
  onReorder: (id: string, index: number) => void;
  onAction: (command: string, id: string) => void;
}

function Row({ task, index, now, onAction }: { task: Task; index: number; now: number; onAction: Props["onAction"] }) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: task.id });
  const b = task.breakdown;
  return <tr ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition, opacity: isDragging ? 0.5 : 1 }} className="border-b border-zinc-800">
    <td className="py-4 pr-3"><div className="flex items-center gap-1">
      <button type="button" className="icon-button cursor-grab touch-none" aria-label={`Move ${task.title}`} {...attributes} {...listeners}><GripVertical size={16} /></button>
      <span className="w-5 text-zinc-500">{index + 1}</span>
      {task.manual_position !== null && <button className="icon-button text-indigo-400" aria-label={`Unpin ${task.title}`} onClick={() => onAction("unpin_task", task.id)}><Pin size={14} /></button>}
      {b?.is_deadline_critical ? <span title="Critical deadline" className="text-red-400"><Flame size={15} /></span> : task.is_top3_locked && <span title="FIFO locked" className="text-zinc-500"><Lock size={14} /></span>}
    </div></td>
    <td className="min-w-36 py-4 pr-4"><div className="font-medium">{task.title}</div>{task.comments && <div className="mt-1 text-xs text-zinc-400">{task.comments}</div>}</td>
    <td className="px-2 tabular-nums">{formatDuration(task.duration_minutes)}</td>
    <td className="px-2 tabular-nums">{task.effort}/10</td>
    <td className="px-2 tabular-nums">{task.urgency}/10</td>
    <td className={`whitespace-nowrap px-2 tabular-nums ${b?.is_deadline_critical ? "text-red-400" : "text-zinc-400"}`}>{task.deadline ? relativeDeadline(task.deadline, now) : "—"}</td>
    <td className="px-2 tabular-nums">{b && <span className="cursor-help underline decoration-dotted underline-offset-4" title={`Urgency: ${b.urgency_pts.toFixed(1)}\nDuration: ${b.duration_pts.toFixed(1)}\nEffort: ${b.effort_pts.toFixed(1)}\nDeadline: ${b.deadline_pts.toFixed(1)}\nCongestion: ${b.congestion_adj.toFixed(1)}`}>{b.total_score.toFixed(1)}</span>}</td>
    <td className="whitespace-nowrap pl-2">
      <button className="icon-button hover:text-emerald-400" aria-label={`Complete ${task.title}`} onClick={() => onAction("complete_task", task.id)}><CheckCircle2 size={17} /></button>
      <button className="icon-button hover:text-red-400" aria-label={`Delete ${task.title}`} onClick={() => onAction("delete_task", task.id)}><Trash2 size={17} /></button>
    </td>
  </tr>;
}

export default function TaskQueueTable({ tasks, now, onReorder, onAction }: Props) {
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }), useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }));
  function dragEnd({ active, over }: DragEndEvent) {
    if (over && active.id !== over.id) {
      const index = tasks.findIndex(t => t.id === over.id);
      if (index >= 0) onReorder(String(active.id), index);
    }
  }
  if (!tasks.length) return <div className="rounded-lg border border-dashed border-zinc-800 py-20 text-center text-sm text-zinc-500">Your queue is empty. Add a task to get started.</div>;
  return <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={dragEnd}>
    <SortableContext items={tasks.map(t => t.id)} strategy={verticalListSortingStrategy}>
      <table className="w-full text-left text-sm">
        <thead><tr className="text-xs text-zinc-500"><th className="pb-3">Order</th><th>Task</th><th>Time</th><th>Effort</th><th>Urgency</th><th>Deadline</th><th>Score</th><th>Actions</th></tr></thead>
        <tbody>
          <tr><td colSpan={8} className="border-b border-zinc-800 py-2 text-[10px] font-semibold tracking-wider text-indigo-400">ACTIVE FOCUS (TOP 3 — FIFO LOCKED)</td></tr>
          {tasks.map((task, index) => <RowWithDivider key={task.id} task={task} index={index} now={now} onAction={onAction} />)}
        </tbody>
      </table>
    </SortableContext>
  </DndContext>;
}

function RowWithDivider(props: { task: Task; index: number; now: number; onAction: Props["onAction"] }) {
  return <>{props.index === 3 && <tr><td colSpan={8} className="border-b border-zinc-800 py-2 text-[10px] font-semibold tracking-wider text-zinc-500">LIVE PRIORITY QUEUE</td></tr>}<Row {...props} /></>;
}
