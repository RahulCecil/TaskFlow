import { useCallback, useEffect, useRef, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import type { WeightsConfig } from "../types";
import { useClickOutside } from "../utils/useClickOutside";

const defaults: WeightsConfig = { w_urgency: 0.3, w_duration: 0.3, w_effort: 0.2, w_deadline: 0.2, w_importance: 0.2, congestion_minutes: 480, critical_buffer_mins: 60 };
const sliders = [["w_urgency", "Urgency"], ["w_duration", "Duration"], ["w_effort", "Effort"], ["w_deadline", "Deadline"], ["w_importance", "Importance"]] as const;

export default function WeightTunerDropdown({ weights, onSave }: { weights: WeightsConfig | null; onSave: (weights: WeightsConfig) => void }) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<WeightsConfig | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>();
  const containerRef = useRef<HTMLDivElement>(null);
  const closeDropdown = useCallback(() => setOpen(false), []);
  useClickOutside(containerRef, closeDropdown, open);
  useEffect(() => { if (weights) setDraft(weights); }, [weights]);
  useEffect(() => () => clearTimeout(timer.current), []);
  function update(next: WeightsConfig) {
    setDraft(next);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => onSave(next), 150);
  }
  return <div className="relative" ref={containerRef}>
    <button className="button flex items-center gap-2" onClick={() => setOpen(!open)} aria-expanded={open} aria-label="Tune weights"><SlidersHorizontal size={16} /> Weights</button>
    {open && draft && <div className="absolute right-0 z-30 mt-2 w-72 rounded-lg border border-zinc-700 bg-zinc-900 p-4 shadow-xl">
      <div className="mb-4 text-sm font-semibold">Priority weights</div>
      {sliders.map(([key, label]) => <div key={key} className="mb-3">
        <label className="label" htmlFor={key}>{label}<span className="float-right text-zinc-200">{draft[key].toFixed(2)}</span></label>
        <input id={key} className="w-full accent-indigo-500" type="range" min="0" max="1" step="0.05" value={draft[key]}
          onChange={e => update({ ...draft, [key]: Number(e.target.value) })} />
      </div>)}
      <label className="label" htmlFor="congestion">Daily capacity (minutes)</label>
      <input id="congestion" className="field" type="number" min="1" value={draft.congestion_minutes}
        onChange={e => { const n = Number(e.target.value); setDraft({ ...draft, congestion_minutes: n }); if (Number.isInteger(n) && n > 0) update({ ...draft, congestion_minutes: n }); }} />
      <button className="button mt-4 w-full" onClick={() => update(defaults)}>Reset Defaults</button>
    </div>}
  </div>;
}
