import { useState } from "react";
import DurationPicker from "./DurationPicker";
import DeadlinePicker from "./DeadlinePicker";
import type { Importance } from "../types";
import { parseDuration } from "../utils/timeFormat";

export interface NewTask {
  title: string;
  durationMinutes: number;
  effort: number;
  urgency: number;
  importance: Importance;
  deadline: string | null;
  comments: string;
}

export default function QuickAddSidebar({ onAdd }: { onAdd: (task: NewTask) => Promise<boolean> }) {
  const [title, setTitle] = useState("");
  const [duration, setDuration] = useState("");
  const [deadline, setDeadline] = useState("");
  const [effort, setEffort] = useState(5);
  const [urgency, setUrgency] = useState(5);
  const [importance, setImportance] = useState<Importance>("medium");
  const [comments, setComments] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    const minutes = parseDuration(duration);
    if (!title.trim() || minutes === null) {
      setError("Enter a title and a duration greater than 00:00 (HH:mm).");
      return;
    }
    setError("");
    setBusy(true);
    try {
      if (await onAdd({ title: title.trim(), durationMinutes: minutes, effort, urgency, importance, deadline: deadline || null, comments })) {
        setTitle(""); setDuration(""); setDeadline(""); setEffort(5); setUrgency(5); setImportance("medium"); setComments("");
      }
    } finally { setBusy(false); }
  }
  return <form onSubmit={submit} className="space-y-5">
    <div><h2 className="font-semibold">Quick add</h2><p className="mt-1 text-xs text-zinc-500">Capture a task and keep moving.</p></div>
    <div><label className="label" htmlFor="title">Task title</label><input id="title" className="field" placeholder="What needs doing?" value={title} onChange={e => setTitle(e.target.value)} /></div>
    <div><span className="label">Expected duration</span><DurationPicker value={duration} onChange={setDuration} /></div>
    <div><span className="label">Deadline</span><DeadlinePicker value={deadline} onChange={setDeadline} /></div>
    <div><label className="label" htmlFor="effort">Expected effort <span className="float-right text-zinc-200">{effort}/10</span></label>
      <input id="effort" className="w-full accent-indigo-500" type="range" min="1" max="10" value={effort} onChange={e => setEffort(Number(e.target.value))} /></div>
    <div><label className="label" htmlFor="urgency">Urgency <span className="float-right text-zinc-200">{urgency}/10</span></label>
      <input id="urgency" className="w-full accent-indigo-500" type="range" min="1" max="10" value={urgency} onChange={e => setUrgency(Number(e.target.value))} /></div>
    <fieldset><legend className="label">Importance</legend>
      <div className="flex gap-2">
        {(["low", "medium", "high"] as const).map(level => <label key={level} className={`flex-1 cursor-pointer rounded-md border px-2 py-2 text-center text-sm capitalize focus-within:ring-2 focus-within:ring-indigo-400 ${importance === level ? "border-indigo-500 bg-indigo-500/20 text-indigo-200" : "border-zinc-700 text-zinc-400 hover:border-zinc-500"}`}>
          <input className="sr-only" type="radio" name="importance" value={level} checked={importance === level} onChange={() => setImportance(level)} />
          {level}
        </label>)}
      </div>
    </fieldset>
    <div><label className="label" htmlFor="comments">Comments <span className="text-zinc-600">(optional)</span></label>
      <input id="comments" className="field" value={comments} onChange={e => setComments(e.target.value)} /></div>
    {error && <p role="alert" className="text-sm text-red-400">{error}</p>}
    <button className="w-full rounded-md bg-indigo-600 px-4 py-2.5 text-sm font-medium hover:bg-indigo-500" disabled={busy}>Add task</button>
  </form>;
}
