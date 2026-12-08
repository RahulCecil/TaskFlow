import { useCallback, useRef, useState } from "react";
import { Filter } from "lucide-react";
import type { TagFilterMode } from "../types";
import { useClickOutside } from "../utils/useClickOutside";

interface Props {
  tags: string[];
  activeTags: string[];
  mode: TagFilterMode;
  onModeChange: (mode: TagFilterMode) => void;
  onToggle: (tag: string) => void;
  onClear: () => void;
}

export default function TagFilterDropdown({ tags, activeTags, mode, onModeChange, onToggle, onClear }: Props) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const closeDropdown = useCallback(() => setOpen(false), []);
  useClickOutside(containerRef, closeDropdown, open);
  return <div className="relative" ref={containerRef}>
    <button className="icon-button relative" onClick={() => setOpen(!open)} aria-expanded={open} aria-label="Filter by tag" title="Filter by tag">
      <Filter size={17} />
      {activeTags.length > 0 && <span className="absolute -right-1 -top-1 rounded-full bg-ubuntu-500 px-1 text-[10px] leading-4 text-white">{activeTags.length}</span>}
    </button>
    {open && <div className="absolute right-0 z-30 mt-2 w-64 rounded-lg border border-zinc-700 bg-zinc-900 p-4 shadow-xl">
      <div className="mb-3 flex items-center justify-between">
        <span className="text-sm font-semibold">Filter by tags</span>
        {activeTags.length > 0 && <button className="text-xs text-ubuntu-300 hover:text-ubuntu-200" onClick={onClear}>Clear</button>}
      </div>
      <fieldset className="mb-3">
        <legend className="mb-1.5 text-xs text-zinc-400">Match selected tags</legend>
        <div className="flex gap-2">
          {(["and", "or"] as const).map(option => <label key={option} className={`flex-1 cursor-pointer rounded-md border px-2 py-1 text-center text-xs focus-within:ring-2 focus-within:ring-ubuntu-400 ${mode === option ? "border-ubuntu-500 bg-ubuntu-500/20 text-ubuntu-200" : "border-zinc-700 text-zinc-400 hover:border-zinc-500"}`}>
            <input className="sr-only" type="radio" name="tag-filter-mode" value={option} checked={mode === option} onChange={() => onModeChange(option)} />
            {option === "and" ? "AND (all)" : "OR (any)"}
          </label>)}
        </div>
      </fieldset>
      {tags.length === 0
        ? <p className="text-xs text-zinc-500">No tags in the current queue.</p>
        : <div className="flex flex-wrap gap-1.5">{tags.map(tag => {
          const active = activeTags.includes(tag);
          return <button key={tag} aria-pressed={active} onClick={() => onToggle(tag)}
            className={`rounded-full border px-2.5 py-0.5 text-xs ${active ? "border-ubuntu-500 bg-ubuntu-500/20 text-ubuntu-200" : "border-zinc-700 text-zinc-400 hover:border-zinc-500"}`}>{tag}</button>;
        })}</div>}
    </div>}
  </div>;
}
