import { DndContext, closestCenter, KeyboardSensor, PointerSensor, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { CheckCircle2, Flame, GripVertical, Pin, Trash2 } from "lucide-react";
import type { Importance, Task } from "../types";
import { daysInQueue, formatCreatedDate, formatDuration, relativeDeadline } from "../utils/timeFormat";

interface Props {
  tasks: Task[];
  activeTags: string[];
  now: number;
  onReorder: (id: string, index: number) => void;
  onAction: (command: string, id: string) => void;
  onImportance: (id: string, importance: Importance) => void;
}

const nextImportance: Record<Importance, Importance> = { high: "medium", medium: "low", low: "high" };
const importanceStyle: Record<Importance, string> = {
  high: "border-red-500/60 bg-red-500/10 text-red-300",
  medium: "border-amber-500/60 bg-amber-500/10 text-amber-300",
  low: "border-zinc-600 bg-zinc-800 text-zinc-400",
};

function tooltip(task: Task): string {
  const b = task.breakdown;
  if (!b) return "";
  return [
    `Radial Distance: ${b.radial_distance.toFixed(3)} (lower = closer)`,
    `Urgency pull: ${b.pull_urgency.toFixed(3)} (coord ${b.c_urgency.toFixed(2)})`,
    `Duration pull: ${b.pull_duration.toFixed(3)} (coord ${b.c_duration.toFixed(2)})`,
    `Deadline pull: ${b.pull_deadline.toFixed(3)} (coord ${b.c_deadline.toFixed(2)})`,
    `Importance pull: ${b.pull_importance.toFixed(3)} (coord ${b.c_importance.toFixed(2)})`,
    `Age pull: ${b.pull_age.toFixed(3)} (coord ${b.c_age.toFixed(2)})`,
    b.is_congestion_stretched ? "Congestion stretch active (1.25x duration axis)" : null,
  ]
    .filter(Boolean)
    .join("\n");
}

function Row({ task, index, now, onAction, onImportance }: { task: Task; index: number; now: number } & Pick<Props, "onAction" | "onImportance">) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: task.id });
  const b = task.breakdown;
  return <tr ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition, opacity: isDragging ? 0.5 : 1 }} className="border-b border-zinc-800">
    <td className="py-4 pr-3"><div className="flex items-center gap-1">
      <button type="button" className="icon-button cursor-grab touch-none" aria-label={`Move ${task.title}`} {...attributes} {...listeners}><GripVertical size={16} /></button>
      <span className="w-5 text-zinc-500">{index + 1}</span>
      {task.manual_position !== null && <button className="icon-button text-ubuntu-400" aria-label={`Unpin ${task.title}`} onClick={() => onAction("unpin_task", task.id)}><Pin size={14} /></button>}
      {b?.is_deadline_critical && <span title="Critical deadline" className="text-red-400"><Flame size={15} /></span>}
    </div></td>
    <td className="min-w-36 py-4 pr-4"><div className="font-medium">{task.title}</div>{task.comments && <div className="mt-1 text-xs text-zinc-400">{task.comments}</div>}
      {task.tags.length > 0 && <div className="mt-1.5 flex flex-wrap gap-1">{task.tags.map(tag => <span key={tag} className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-300">{tag}</span>)}</div>}</td>
    <td className="px-2 tabular-nums">{formatDuration(task.duration_minutes)}</td>
    <td className="px-2 tabular-nums">{task.urgency}/10</td>
    <td className="px-2"><button type="button" className={`rounded-full border px-2.5 py-0.5 text-xs font-medium capitalize hover:brightness-125 ${importanceStyle[task.importance]}`}
      title="Click to change importance" aria-label={`Importance of ${task.title}: ${task.importance}. Click to change`}
      onClick={() => onImportance(task.id, nextImportance[task.importance])}>{task.importance}</button></td>
    <td className={`whitespace-nowrap px-2 tabular-nums ${b?.is_deadline_critical ? "text-red-400" : "text-zinc-400"}`}>{task.deadline ? relativeDeadline(task.deadline, now) : "—"}</td>
    <td className="whitespace-nowrap px-2 tabular-nums text-zinc-400">
      <span className="cursor-help underline decoration-dotted underline-offset-4" title={`Created ${formatCreatedDate(task.created_at)}`}>{daysInQueue(task.created_at, now)}d</span>
    </td>
    <td className="px-2 tabular-nums">{b && <span className="cursor-help underline decoration-dotted underline-offset-4" title={tooltip(task)}>{b.radial_distance.toFixed(3)}</span>}</td>
    <td className="whitespace-nowrap pl-2">
      <button className="icon-button hover:text-emerald-400" aria-label={`Complete ${task.title}`} onClick={() => onAction("complete_task", task.id)}><CheckCircle2 size={17} /></button>
      <button className="icon-button hover:text-red-400" aria-label={`Delete ${task.title}`} onClick={() => onAction("delete_task", task.id)}><Trash2 size={17} /></button>
    </td>
  </tr>;
}

export default function TaskQueueTable({ tasks, activeTags, now, onReorder, onAction, onImportance }: Props) {
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }), useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }));
  function dragEnd({ active, over }: DragEndEvent) {
    if (over && active.id !== over.id) {
      const index = tasks.findIndex(t => t.id === over.id);
      if (index >= 0) onReorder(String(active.id), index);
    }
  }
  if (!tasks.length) return <div className="rounded-lg border border-dashed border-zinc-800 py-20 text-center text-sm text-zinc-500">Your queue is empty. Add a task to get started.</div>;
  const fullIndex = new Map(tasks.map((task, index) => [task.id, index]));
  const visible = activeTags.length ? tasks.filter(t => activeTags.every(tag => t.tags.includes(tag))) : tasks;
  if (!visible.length) return <div className="rounded-lg border border-dashed border-zinc-800 py-20 text-center text-sm text-zinc-500">No tasks match the selected tags.</div>;
  return <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={dragEnd}>
    <SortableContext items={visible.map(t => t.id)} strategy={verticalListSortingStrategy}>
      <table className="w-full text-left text-sm">
        <thead><tr className="text-xs text-zinc-500"><th className="pb-3">Order</th><th>Task</th><th>Time</th><th>Urgency</th><th>Importance</th><th>Deadline</th><th>Days in queue</th>        <th>Radius</th><th>Actions</th></tr></thead>        <tbody>
          <tr><td colSpan={9} className="border-b border-zinc-800 py-2 text-[10px] font-semibold tracking-wider text-ubuntu-400">ACTIVE FOCUS (TOP 3)</td></tr>
          {visible.map((task, position) => {
            const index = fullIndex.get(task.id) ?? position;
            const previous = position > 0 ? fullIndex.get(visible[position - 1].id) ?? 0 : -1;
            const startsLiveQueue = index >= 3 && previous < 3;
            return <RowWithDivider key={task.id} task={task} index={index} showLiveDivider={startsLiveQueue} now={now} onAction={onAction} onImportance={onImportance} />;
          })}
        </tbody>
      </table>
    </SortableContext>
  </DndContext>;
}

function RowWithDivider(props: { task: Task; index: number; showLiveDivider: boolean; now: number } & Pick<Props, "onAction" | "onImportance">) {
  const { showLiveDivider, ...row } = props;
  return <>{showLiveDivider && <tr><td colSpan={9} className="border-b border-zinc-800 py-2 text-[10px] font-semibold tracking-wider text-zinc-500">LIVE PRIORITY QUEUE</td></tr>}<Row {...row} /></>;
}

