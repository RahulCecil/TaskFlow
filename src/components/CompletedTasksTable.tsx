import { Trash2 } from "lucide-react";
import type { Importance, Task } from "../types";
import { formatDuration } from "../utils/timeFormat";

interface Props {
  tasks: Task[];
  onDelete: (id: string) => void;
}

const importanceStyle: Record<Importance, string> = {
  high: "border-red-500/60 bg-red-500/10 text-red-300",
  medium: "border-amber-500/60 bg-amber-500/10 text-amber-300",
  low: "border-zinc-600 bg-zinc-800 text-zinc-400",
};

export default function CompletedTasksTable({ tasks, onDelete }: Props) {
  if (!tasks.length) {
    return (
      <div className="rounded-lg border border-dashed border-zinc-800 py-20 text-center text-sm text-zinc-500">
        No completed tasks yet.
      </div>
    );
  }

  return (
    <table className="w-full text-left text-sm">
      <thead>
        <tr className="text-xs text-zinc-500">
          <th className="pb-3">Task</th>
          <th>Time</th>
          <th>Urgency</th>
          <th>Importance</th>
          <th>Created</th>
          <th>Completed</th>
          <th>Actions</th>
        </tr>
      </thead>
      <tbody>
        {tasks.map(task => (
          <tr key={task.id} className="border-b border-zinc-800">
            <td className="min-w-36 py-4 pr-4">
              <div className="font-medium text-zinc-200">{task.title}</div>
              {task.comments && <div className="mt-1 whitespace-pre-line text-xs text-zinc-400">{task.comments}</div>}
              {task.tags.length > 0 && (
                <div className="mt-1.5 flex flex-wrap gap-1">
                  {task.tags.map(tag => (
                    <span key={tag} className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-300">
                      {tag}
                    </span>
                  ))}
                </div>
              )}
            </td>
            <td className="px-2 tabular-nums">{formatDuration(task.duration_minutes)}</td>
            <td className="px-2 tabular-nums">{task.urgency}/10</td>
            <td className="px-2">
              <span className={`inline-block rounded-full border px-2.5 py-0.5 text-xs font-medium capitalize ${importanceStyle[task.importance]}`}>
                {task.importance}
              </span>
            </td>
            <td className="whitespace-nowrap px-2 text-zinc-400 tabular-nums">
              {new Date(task.created_at).toLocaleDateString()}
            </td>
            <td className="whitespace-nowrap px-2 text-zinc-400 tabular-nums">
              {task.completed_at ? new Date(task.completed_at).toLocaleString() : "—"}
            </td>
            <td className="whitespace-nowrap pl-2">
              <button
                className="icon-button p-2.5 hover:text-red-400"
                aria-label={`Delete ${task.title}`}
                onClick={() => onDelete(task.id)}
              >
                <Trash2 size={20} />
              </button>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
