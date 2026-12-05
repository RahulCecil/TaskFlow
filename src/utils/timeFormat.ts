export const pad = (value: number) => String(value).padStart(2, "0");

export function formatDuration(minutes: number): string {
  return `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;
}

export function parseDuration(value: string): number | null {
  const match = /^(\d{2}):(\d{2})$/.exec(value);
  if (!match || Number(match[2]) > 59) return null;
  const minutes = Number(match[1]) * 60 + Number(match[2]);
  return minutes > 0 ? minutes : null;
}

export function relativeDeadline(deadline: string, now: number): string {
  const remaining = new Date(deadline).getTime() - now;
  if (remaining <= 0) return "OVERDUE";
  const minutes = Math.ceil(remaining / 60000);
  return `in ${Math.floor(minutes / 60)}h ${pad(minutes % 60)}m`;
}
