import { useCallback, useRef, useState } from "react";
import { formatDuration, pad, parseDuration } from "../utils/timeFormat";
import { useClickOutside } from "../utils/useClickOutside";

interface Props { value: string; onChange: (value: string) => void }

export default function DurationPicker({ value, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const closePicker = useCallback(() => setOpen(false), []);
  useClickOutside(containerRef, closePicker, open);
  const minutes = parseDuration(value) ?? 0;
  function changeDigits(input: string) {
    const digits = input.replace(/\D/g, "").slice(0, 4);
    onChange(digits.length > 2 ? `${digits.slice(0, 2)}:${digits.slice(2)}` : digits);
  }
  return <div className="relative" ref={containerRef}>
    <div className="flex gap-2">
      <input className="field tabular-nums" aria-label="Expected duration" placeholder="HH:mm" inputMode="numeric"
        value={value} onClick={() => setOpen(true)} onChange={e => changeDigits(e.target.value)} />
      <button type="button" className="button" onClick={() => setOpen(!open)} aria-expanded={open} aria-label="Choose duration">⌄</button>
    </div>
    {open && <div className="absolute z-20 mt-2 w-72 rounded-lg border border-zinc-700 bg-zinc-900 p-3 shadow-xl">
      <div className="label">Hours</div>
      <div className="grid grid-cols-7 gap-1">{Array.from({ length: 13 }, (_, h) =>
        <button type="button" key={h} className="button !p-1 tabular-nums" onClick={() => onChange(formatDuration(h * 60 + minutes % 60))}>{pad(h)}</button>)}</div>
      <div className="label mt-3">Minutes</div>
      <div className="grid grid-cols-4 gap-1">{[0, 15, 30, 45].map(m =>
        <button type="button" key={m} className="button !p-1 tabular-nums" onClick={() => onChange(formatDuration(Math.floor(minutes / 60) * 60 + m))}>{pad(m)}</button>)}</div>
      <label className="label mt-3">Any minute (00–59)
        <input type="number" className="field mt-1" min="0" max="59" value={minutes % 60}
          onChange={e => { const m = Number(e.target.value); if (m >= 0 && m <= 59) onChange(formatDuration(Math.floor(minutes / 60) * 60 + m)); }} />
      </label>
      <button type="button" className="button mt-2 w-full" onClick={() => setOpen(false)}>Done</button>
    </div>}
  </div>;
}
