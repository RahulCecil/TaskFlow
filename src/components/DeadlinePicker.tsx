import { useCallback, useRef, useState } from "react";
import { pad } from "../utils/timeFormat";
import { useClickOutside } from "../utils/useClickOutside";

interface Props { value: string; onChange: (value: string) => void }
const datePart = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const timePart = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

export default function DeadlinePicker({ value, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const closePicker = useCallback(() => setOpen(false), []);
  useClickOutside(containerRef, closePicker, open);
  const [month, setMonth] = useState(() => { const d = new Date(); return new Date(d.getFullYear(), d.getMonth(), 1); });
  const selected = value ? new Date(value) : null;
  const year = month.getFullYear(), monthIndex = month.getMonth();
  const days = new Date(year, monthIndex + 1, 0).getDate();
  function setDate(date: string, time: string) {
    const d = new Date(`${date}T${time}`);
    if (!Number.isNaN(d.getTime())) onChange(d.toISOString());
  }
  function preset(tomorrow: boolean, hour: number) {
    const d = new Date();
    d.setDate(d.getDate() + (tomorrow ? 1 : 0));
    d.setHours(hour, 0, 0, 0);
    onChange(d.toISOString());
    setMonth(new Date(d.getFullYear(), d.getMonth(), 1));
  }
  return <div className="relative" ref={containerRef} onKeyDown={e => { if (open && e.key === "Escape") { e.stopPropagation(); triggerRef.current?.focus(); closePicker(); } }}>
    <button ref={triggerRef} type="button" className="field text-left" onClick={() => setOpen(!open)} aria-expanded={open}>
      {selected ? `${datePart(selected)} ${timePart(selected)}` : "No deadline"}
    </button>
    {open && <div className="absolute right-0 z-20 mt-2 w-72 rounded-lg border border-zinc-700 bg-zinc-900 p-3 shadow-xl">
      <div className="mb-2 flex items-center justify-between">
        <button type="button" className="icon-button" onClick={() => setMonth(new Date(year, monthIndex - 1, 1))} aria-label="Previous month">‹</button>
        <span className="text-sm">{month.toLocaleDateString(undefined, { month: "long", year: "numeric" })}</span>
        <button type="button" className="icon-button" onClick={() => setMonth(new Date(year, monthIndex + 1, 1))} aria-label="Next month">›</button>
      </div>
      <div className="grid grid-cols-7 gap-1 text-center text-xs">
        {["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].map(d => <span key={d} className="text-zinc-500">{d}</span>)}
        {Array.from({ length: month.getDay() }, (_, i) => <span key={`blank-${i}`} />)}
        {Array.from({ length: days }, (_, i) => {
          const date = `${year}-${pad(monthIndex + 1)}-${pad(i + 1)}`;
          const isToday = datePart(new Date()) === date;
          return <button type="button" key={date} className={`rounded p-1 hover:bg-zinc-700 ${selected && datePart(selected) === date ? "bg-ubuntu-600" : ""} ${isToday ? "font-semibold ring-1 ring-ubuntu-400" : ""}`}
            onClick={() => setDate(date, selected ? timePart(selected) : "09:00")}>{i + 1}</button>;
        })}
      </div>
      <div className="label mt-3">Time (24-hour)</div>
      <div className="flex items-center gap-1">
        <select className="field" aria-label="Deadline hour" value={selected ? pad(selected.getHours()) : "09"}
          onChange={e => setDate(selected ? datePart(selected) : datePart(new Date()), `${e.target.value}:${selected ? pad(selected.getMinutes()) : "00"}`)}>
          {Array.from({ length: 24 }, (_, i) => <option key={i} value={pad(i)}>{pad(i)}</option>)}
        </select>
        <span>:</span>
        <select className="field" aria-label="Deadline minute" value={selected ? pad(selected.getMinutes()) : "00"}
          onChange={e => setDate(selected ? datePart(selected) : datePart(new Date()), `${selected ? pad(selected.getHours()) : "09"}:${e.target.value}`)}>
          {Array.from({ length: 60 }, (_, i) => <option key={i} value={pad(i)}>{pad(i)}</option>)}
        </select>
      </div>
      <div className="mt-2 flex flex-wrap gap-1">
        <button type="button" className="button !px-2 !py-1" onClick={() => preset(false, 17)}>Today 17:00</button>
        <button type="button" className="button !px-2 !py-1" onClick={() => preset(true, 9)}>Tomorrow 09:00</button>
        <button type="button" className="button !px-2 !py-1" onClick={() => onChange("")}>Clear</button>
      </div>
    </div>}
  </div>;
}
