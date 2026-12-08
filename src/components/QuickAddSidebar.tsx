import { useState } from "react";
import DurationPicker from "./DurationPicker";
import DeadlinePicker from "./DeadlinePicker";
import type { Importance } from "../types";
import { MAX_COMMENT_LENGTH } from "../constants";
import { parseDuration } from "../utils/timeFormat";

export interface NewTask {
  title: string;
  durationMinutes: number;
  urgency: number;
  importance: Importance;
  deadline: string | null;
  comments: string;
  tags: string[];
}

const MAX_TAGS_PER_TASK = 3;
const MAX_TAG_LENGTH = 24;
const SUGGESTION_LIMIT = 8;

export default function QuickAddSidebar({ onAdd, knownTags }: { onAdd: (task: NewTask) => Promise<boolean>; knownTags: string[] }) {
  const [title, setTitle] = useState("");
  const [duration, setDuration] = useState("");
  const [deadline, setDeadline] = useState("");
  const [urgency, setUrgency] = useState(5);
  const [importance, setImportance] = useState<Importance>("medium");
  const [comments, setComments] = useState("");
  const [tags, setTags] = useState<string[]>([]);
  const [tagInput, setTagInput] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const query = tagInput.trim().toLowerCase();
  const suggestions = knownTags.filter(tag => !tags.includes(tag) && tag.includes(query)).slice(0, SUGGESTION_LIMIT);

  function addTag(raw: string) {
    const tag = raw.trim().toLowerCase();
    if (!tag || tag.length > MAX_TAG_LENGTH || tags.includes(tag) || tags.length >= MAX_TAGS_PER_TASK) return;
    setTags([...tags, tag]);
    setTagInput("");
  }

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
      if (await onAdd({ title: title.trim(), durationMinutes: minutes, urgency, importance, deadline: deadline || null, comments, tags })) {
        setTitle(""); setDuration(""); setDeadline(""); setUrgency(5); setImportance("medium"); setComments(""); setTags([]); setTagInput("");
      }
    } finally { setBusy(false); }
  }
  return <form onSubmit={submit} className="space-y-5">
    <div><h2 className="font-semibold">Quick add</h2><p className="mt-1 text-xs text-zinc-500">Capture a task and keep moving.</p></div>
    <div><label className="label" htmlFor="title">Task title</label><input id="title" className="field" placeholder="What needs doing?" value={title} onChange={e => setTitle(e.target.value)} /></div>
    <div className="grid grid-cols-2 gap-3">
      <div><span className="label">Expected duration</span><DurationPicker value={duration} onChange={setDuration} /></div>
      <div><span className="label">Deadline</span><DeadlinePicker value={deadline} onChange={setDeadline} /></div>
    </div>
    <div><label className="label" htmlFor="urgency">Urgency <span className="float-right text-zinc-200">{urgency}/10</span></label>
      <input id="urgency" className="w-full accent-ubuntu-500" type="range" min="1" max="10" value={urgency} onChange={e => setUrgency(Number(e.target.value))} /></div>
    <fieldset><legend className="label">Importance</legend>
      <div className="flex gap-2">
        {(["low", "medium", "high"] as const).map(level => <label key={level} className={`flex-1 cursor-pointer rounded-md border px-2 py-2 text-center text-sm capitalize focus-within:ring-2 focus-within:ring-ubuntu-400 ${importance === level ? "border-ubuntu-500 bg-ubuntu-500/20 text-ubuntu-200" : "border-zinc-700 text-zinc-400 hover:border-zinc-500"}`}>
          <input className="sr-only" type="radio" name="importance" value={level} checked={importance === level} onChange={() => setImportance(level)} />
          {level}
        </label>)}
      </div>
    </fieldset>
    <div><label className="label" htmlFor="comments">Comments <span className="text-zinc-600">(optional, {comments.length}/{MAX_COMMENT_LENGTH})</span></label>
      <textarea id="comments" className="field resize-none" rows={2} maxLength={MAX_COMMENT_LENGTH} value={comments} onChange={e => setComments(e.target.value)} /></div>
    <div><span className="label">Tags <span className="text-zinc-600">(optional, up to {MAX_TAGS_PER_TASK})</span></span>
      {tags.length > 0 && <div className="mb-2 flex flex-wrap gap-1.5">{tags.map(tag => <button type="button" key={tag} className="rounded-full border border-ubuntu-500 bg-ubuntu-500/20 px-2.5 py-0.5 text-xs text-ubuntu-200 hover:bg-ubuntu-500/30" aria-label={`Remove tag ${tag}`} onClick={() => setTags(tags.filter(t => t !== tag))}>{tag} ×</button>)}</div>}
      {tags.length < MAX_TAGS_PER_TASK && <>
        <input id="tag-input" className="field" placeholder="Type a tag and press Enter" maxLength={MAX_TAG_LENGTH} value={tagInput}
          onChange={e => setTagInput(e.target.value)}
          onKeyDown={e => { if (e.key === "Enter") { e.preventDefault(); addTag(tagInput); } }} />
        {suggestions.length > 0 && <div className="mt-2 flex flex-wrap gap-1.5">{suggestions.map(tag => <button type="button" key={tag} className="rounded-full border border-zinc-700 px-2.5 py-0.5 text-xs text-zinc-400 hover:border-zinc-500 hover:text-zinc-200" onClick={() => addTag(tag)}>+ {tag}</button>)}</div>}
      </>}
    </div>
    {error && <p role="alert" className="text-sm text-red-400">{error}</p>}
    <button className="w-full rounded-md bg-ubuntu-600 px-4 py-2.5 text-sm font-medium hover:bg-ubuntu-500" disabled={busy}>Add task</button>
  </form>;
}
