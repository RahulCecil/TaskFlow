import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MAX_NOTES_LENGTH } from "../constants";

interface Props {
  taskId: string;
  taskTitle: string;
  onClose: () => void;
}

export default function TaskNotesDialog({ taskId, taskTitle, onClose }: Props) {
  const [notes, setNotes] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    invoke<string>("get_task_notes", { id: taskId })
      .then(value => { if (active) { setNotes(value); setLoaded(true); } })
      .catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, [taskId]);

  async function save() {
    setSaving(true);
    try {
      await invoke("save_task_notes", { id: taskId, notes });
      onClose();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="task-notes-title"
        className="w-full max-w-md rounded-lg border border-zinc-800 bg-zinc-900 p-5 shadow-xl"
      >
        <h2 id="task-notes-title" className="truncate font-semibold text-zinc-100">Notes: {taskTitle}</h2>
        <textarea
          aria-label="Notes"
          className="field mt-3 w-full resize-none"
          rows={8}
          maxLength={MAX_NOTES_LENGTH}
          value={notes}
          disabled={!loaded || saving}
          onChange={e => setNotes(e.target.value)}
          autoFocus
        />
        <div className="mt-1 text-right text-xs text-zinc-500">{notes.length}/{MAX_NOTES_LENGTH}</div>
        {error && <p role="alert" className="mt-2 text-sm text-red-300">{error}</p>}
        <div className="mt-4 flex justify-end gap-2">
          <button type="button" className="button" onClick={onClose} disabled={saving}>Cancel</button>
          <button type="button" className="button" onClick={() => void save()} disabled={!loaded || saving}>Save</button>
        </div>
      </div>
    </div>
  );
}
