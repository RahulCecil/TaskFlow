import { useState } from "react";
import { DndContext, closestCenter, KeyboardSensor, PointerSensor, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Check, CheckCircle2, Flame, GripVertical, Pencil, Pin, Trash2, X } from "lucide-react";
import type { Importance, TagFilterMode, Task } from "../types";
import { MAX_COMMENT_LENGTH, MAX_TAGS_PER_TASK } from "../constants";
import { daysInQueue, formatCreatedDate, formatDuration, parseDuration, relativeDeadline } from "../utils/timeFormat";
import DeadlinePicker from "./DeadlinePicker";
import DurationPicker from "./DurationPicker";
import TaskNotesDialog from "./TaskNotesDialog";

interface TaskUpdate {
  title: string;
  durationMinutes: number;
  urgency: number;
  importance: Importance;
  deadline: string | null;
  comments: string;
  tags: string[];
}

interface Props {
  tasks: Task[];
  activeTags: string[];
  tagFilterMode: TagFilterMode;
  knownTags: string[];
  now: number;
  onReorder: (id: string, index: number) => void;
  onAction: (command: string, id: string) => void;
  onImportance: (id: string, importance: Importance) => void;
  onUpdate: (id: string, task: TaskUpdate) => void;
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

function toLocalDeadlineInput(deadline: string | null): string {
  if (!deadline) return "";
  const d = new Date(deadline);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const MAX_TAG_LENGTH = 24;
const SUGGESTION_LIMIT = 6;

function Row({ task, index, now, knownTags, onAction, onImportance, onUpdate, onOpenNotes }: { task: Task; index: number; now: number; onOpenNotes: (task: Task) => void } & Pick<Props, "knownTags" | "onAction" | "onImportance" | "onUpdate">) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: task.id });
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(task.title);
  const [duration, setDuration] = useState(formatDuration(task.duration_minutes));
  const [urgency, setUrgency] = useState(task.urgency);
  const [importance, setImportance] = useState<Importance>(task.importance);
  const [deadline, setDeadline] = useState(toLocalDeadlineInput(task.deadline));
  const [comments, setComments] = useState(task.comments);
  const [tags, setTags] = useState<string[]>(task.tags);
  const [tagInput, setTagInput] = useState("");
  const b = task.breakdown;
  const tagQuery = tagInput.trim().toLowerCase();
  const tagSuggestions = knownTags.filter(tag => !tags.includes(tag) && tag.includes(tagQuery)).slice(0, SUGGESTION_LIMIT);

  function addTag(raw: string) {
    const tag = raw.trim().toLowerCase();
    if (!tag || tag.length > MAX_TAG_LENGTH || tags.includes(tag) || tags.length >= MAX_TAGS_PER_TASK) return;
    setTags([...tags, tag]);
    setTagInput("");
  }

  function startEdit() {
    setTitle(task.title);
    setDuration(formatDuration(task.duration_minutes));
    setUrgency(task.urgency);
    setImportance(task.importance);
    setDeadline(toLocalDeadlineInput(task.deadline));
    setComments(task.comments);
    setTags(task.tags);
    setTagInput("");
    setEditing(true);
  }

  function saveEdit() {
    const trimmed = title.trim();
    const mins = parseDuration(duration);
    if (!trimmed || !mins || mins <= 0 || urgency < 1 || urgency > 10) return;
    onUpdate(task.id, {
      title: trimmed,
      durationMinutes: mins,
      urgency,
      importance,
      deadline: deadline ? new Date(deadline).toISOString() : null,
      comments: comments.trim(),
      tags,
    });
    setEditing(false);
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      saveEdit();
    } else if (e.key === "Escape") {
      setEditing(false);
    }
  }

  if (editing) {
    return <tr ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition }} className="border-b border-zinc-800 bg-zinc-900/60">
      <td className="py-3 pr-3"><div className="flex items-center gap-1">
        <span className="w-5 text-zinc-500">{index + 1}</span>
      </div></td>
      <td className="min-w-44 py-3 pr-4">
        <div className="flex flex-col gap-1.5">
          <input className="input py-1 text-sm" value={title} onChange={e => setTitle(e.target.value)} onKeyDown={onKeyDown} placeholder="Task title" autoFocus />
          <textarea className="input w-full resize-none py-1 text-xs text-zinc-300" rows={2} maxLength={MAX_COMMENT_LENGTH} value={comments} onChange={e => setComments(e.target.value)} onKeyDown={e => { if (e.key === "Escape") setEditing(false); }} placeholder="Comments" aria-label="Comments" />
          <span className="text-xs text-zinc-500">{comments.length}/{MAX_COMMENT_LENGTH}</span>
          {tags.length > 0 && <div className="flex flex-wrap gap-1">{tags.map(tag => <button type="button" key={tag} className="rounded-full border border-ubuntu-500 bg-ubuntu-500/20 px-2 py-0.5 text-[10px] text-ubuntu-200 hover:bg-ubuntu-500/30" aria-label={`Remove tag ${tag}`} onClick={() => setTags(tags.filter(t => t !== tag))}>{tag} ×</button>)}</div>}
          {tags.length < MAX_TAGS_PER_TASK && <>
            <input className="input py-1 text-xs text-zinc-300" placeholder="Type a tag and press Enter" maxLength={MAX_TAG_LENGTH} value={tagInput}
              onChange={e => setTagInput(e.target.value)}
              onKeyDown={e => { if (e.key === "Enter") { e.preventDefault(); addTag(tagInput); } else if (e.key === "Escape") { setEditing(false); } }} />
            {tagSuggestions.length > 0 && <div className="flex flex-wrap gap-1">{tagSuggestions.map(tag => <button type="button" key={tag} className="rounded-full border border-zinc-700 px-2 py-0.5 text-[10px] text-zinc-400 hover:border-zinc-500 hover:text-zinc-200" onClick={() => addTag(tag)}>+ {tag}</button>)}</div>}
          </>}
        </div>
      </td>
      <td className="px-2"><DurationPicker value={duration} onChange={setDuration} /></td>
      <td className="px-2"><input type="number" min={1} max={10} className="input w-16 py-1 text-center tabular-nums" value={urgency} onChange={e => setUrgency(Number(e.target.value))} onKeyDown={onKeyDown} /></td>
      <td className="px-2">
        <select className="input py-1 text-xs capitalize" value={importance} onChange={e => setImportance(e.target.value as Importance)}>
          <option value="high">high</option>
          <option value="medium">medium</option>
          <option value="low">low</option>
        </select>
      </td>
      <td className="px-2"><DeadlinePicker value={deadline} onChange={setDeadline} /></td>
      <td className="whitespace-nowrap px-2 tabular-nums text-zinc-400">{daysInQueue(task.created_at, now)}d</td>
      <td className="px-2 tabular-nums">{b && b.radial_distance.toFixed(3)}</td>
      <td className="whitespace-nowrap pl-2">
        <button type="button" className="icon-button hover:text-emerald-400" aria-label={`Save ${task.title}`} title="Save" onClick={saveEdit}><Check size={17} /></button>
        <button type="button" className="icon-button hover:text-zinc-200" aria-label={`Cancel editing ${task.title}`} title="Cancel" onClick={() => setEditing(false)}><X size={17} /></button>
      </td>
    </tr>;
  }

  return <tr ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition, opacity: isDragging ? 0.5 : 1 }} className="border-b border-zinc-800">
    <td className="py-4 pr-3"><div className="flex items-center gap-1">
      <button type="button" className="icon-button cursor-grab touch-none" aria-label={`Move ${task.title}`} {...attributes} {...listeners}><GripVertical size={16} /></button>
      <span className="w-5 text-zinc-500">{index + 1}</span>
      {task.manual_position !== null && <button className="icon-button text-ubuntu-400" aria-label={`Unpin ${task.title}`} onClick={() => onAction("unpin_task", task.id)}><Pin size={14} /></button>}
      {b?.is_deadline_critical && <span title="Critical deadline" className="text-red-400"><Flame size={15} /></span>}
    </div></td>
    <td className="min-w-36 max-w-64 break-words py-4 pr-4"><button type="button" className="text-left font-medium hover:text-ubuntu-400" title="Open notes" onClick={() => onOpenNotes(task)}>{task.title}</button>{task.comments && <div className="mt-1 line-clamp-2 whitespace-pre-line text-xs text-zinc-400" title={task.comments}>{task.comments}</div>}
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
      <div className="flex items-center gap-1">
        <button className="icon-button p-2.5 text-emerald-400 hover:text-emerald-300" aria-label={`Complete ${task.title}`} onClick={() => onAction("complete_task", task.id)}><CheckCircle2 size={20} /></button>
        <button type="button" className="icon-button p-2.5 hover:text-ubuntu-400" aria-label={`Edit ${task.title}`} title="Edit task" onClick={startEdit}><Pencil size={19} /></button>
        <button className="icon-button p-2.5 hover:text-red-400" aria-label={`Delete ${task.title}`} onClick={() => onAction("delete_task", task.id)}><Trash2 size={20} /></button>
      </div>
    </td>
  </tr>;
}

export default function TaskQueueTable({ tasks, activeTags, tagFilterMode, knownTags, now, onReorder, onAction, onImportance, onUpdate }: Props) {
  const [notesTask, setNotesTask] = useState<Task | null>(null);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }), useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }));
  function dragEnd({ active, over }: DragEndEvent) {
    if (over && active.id !== over.id) {
      const index = tasks.findIndex(t => t.id === over.id);
      if (index >= 0) onReorder(String(active.id), index);
    }
  }
  if (!tasks.length) return <div className="rounded-lg border border-dashed border-zinc-800 py-20 text-center text-sm text-zinc-500">Your queue is empty. Add a task to get started.</div>;
  const fullIndex = new Map(tasks.map((task, index) => [task.id, index]));
  const visible = activeTags.length
    ? tasks.filter(t => tagFilterMode === "and" ? activeTags.every(tag => t.tags.includes(tag)) : activeTags.some(tag => t.tags.includes(tag)))
    : tasks;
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
            return <RowWithDivider key={task.id} task={task} index={index} showLiveDivider={startsLiveQueue} now={now} knownTags={knownTags} onAction={onAction} onImportance={onImportance} onUpdate={onUpdate} onOpenNotes={setNotesTask} />;
          })}
        </tbody>
      </table>
    </SortableContext>
    {notesTask && <TaskNotesDialog key={notesTask.id} taskId={notesTask.id} taskTitle={notesTask.title} onClose={() => setNotesTask(null)} />}
  </DndContext>;
}

function RowWithDivider(props: { task: Task; index: number; showLiveDivider: boolean; now: number; onOpenNotes: (task: Task) => void } & Pick<Props, "knownTags" | "onAction" | "onImportance" | "onUpdate">) {
  const { showLiveDivider, ...row } = props;
  return <>{showLiveDivider && <tr><td colSpan={9} className="border-b border-zinc-800 py-2 text-[10px] font-semibold tracking-wider text-zinc-500">LIVE PRIORITY QUEUE</td></tr>}<Row {...row} /></>;
}

