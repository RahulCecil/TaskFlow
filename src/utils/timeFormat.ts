export const pad = (value: number) => String(value).padStart(2, "0");

export function formatDuration(minutes: number): string {
  return `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;
}

export function formatTotalDuration(minutes: number): string {
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return `${days}d ${pad(hours)}h ${pad(mins)}m`;
  return `${pad(hours)}h ${pad(mins)}m`;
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
  const totalMinutes = Math.ceil(remaining / 60000);
  const days = Math.floor(totalMinutes / 1440);
  const hours = Math.floor((totalMinutes % 1440) / 60);
  const minutes = totalMinutes % 60;
  if (days > 0) return `in ${days}d ${pad(hours)}h ${pad(minutes)}m`;
  return `in ${hours}h ${pad(minutes)}m`;
}

const MS_PER_DAY = 86_400_000;

export function daysInQueue(createdAt: string, now: number): number {
  const createdMs = new Date(createdAt).getTime();
  if (Number.isNaN(createdMs)) return 0;
  return Math.max(0, Math.floor((now - createdMs) / MS_PER_DAY));
}

export function formatCreatedDate(createdAt: string): string {
  const date = new Date(createdAt);
  if (Number.isNaN(date.getTime())) return "Unknown";
  return date.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}
