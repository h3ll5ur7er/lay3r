/** Small, pure formatting helpers (unit-tested). */

/** "1 h 26 m", "38 m", "45 s". */
export function duration(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h > 0) return `${h} h ${String(m).padStart(2, '0')} m`;
  if (m > 0) return `${m} m`;
  return `${s} s`;
}

/** Clock time of `now + seconds` as "21:40". */
export function clockAfter(now: Date, seconds: number): string {
  const t = new Date(now.getTime() + seconds * 1000);
  return `${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}`;
}

/** "12 min ago", "just now", "3 h ago". */
export function ago(now: number, then: number): string {
  const s = Math.max(0, (now - then) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  return `${Math.floor(s / 3600)} h ago`;
}

/** Greeting by local time of day. */
export function greeting(d: Date): string {
  const h = d.getHours();
  if (h < 5) return 'Good night.';
  if (h < 12) return 'Good morning.';
  if (h < 18) return 'Good afternoon.';
  return 'Good evening.';
}

const WORDS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six'];

/** "Two printing." — the headline of the workshop. */
export function printingHeadline(count: number): string {
  if (count === 0) return 'All quiet.';
  return `${WORDS[count] ?? count} printing.`;
}
