// Showing timestamps from topic headers and history file names.

/** Parse `2026-11-26T05:50:01Z` (what the backend writes). */
export function parseStamp(stamp: string): Date | null {
  const d = new Date(stamp);
  return Number.isNaN(d.getTime()) ? null : d;
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/**
 * How long ago, in words — "just now", "12 minutes ago", "3 days ago" — and
 * a plain date once it's beyond a week, which is where "37 days ago" stops
 * being easier to read than the date itself.
 */
export function timeAgo(stamp: string, now: Date = new Date()): string {
  const at = parseStamp(stamp);
  if (!at) return stamp;
  const ms = now.getTime() - at.getTime();
  if (ms < 0) return "just now"; // a clock skew between machines
  if (ms < MINUTE) return "just now";
  if (ms < HOUR) {
    const n = Math.floor(ms / MINUTE);
    return `${n} minute${n > 1 ? "s" : ""} ago`;
  }
  if (ms < DAY) {
    const n = Math.floor(ms / HOUR);
    return `${n} hour${n > 1 ? "s" : ""} ago`;
  }
  if (ms < 7 * DAY) {
    const n = Math.floor(ms / DAY);
    return `${n} day${n > 1 ? "s" : ""} ago`;
  }
  return at.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

/** Date and time of day, for the exact value behind a "2 hours ago". */
export function fullTime(stamp: string): string {
  const at = parseStamp(stamp);
  return at ? at.toLocaleString() : stamp;
}
