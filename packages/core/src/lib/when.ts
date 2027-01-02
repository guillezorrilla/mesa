// Days and clock times as a person says them, in the local time zone. Pure, so both apps bundle it.

/** The time of day: 7:03 PM. */
export const clock = (at: string | number | Date) =>
  new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

/** Whether two times are on one day here. */
export const sameDay = (a: string | number | Date, b: string | number | Date) =>
  new Date(a).toDateString() === new Date(b).toDateString();

const monthDay = (at: Date) => at.toLocaleDateString([], { month: 'short', day: 'numeric' });
const weekday = (at: Date) => at.toLocaleDateString([], { weekday: 'long' });

/** A date in full words: 3 October. */
export const longDay = (at: string) =>
  new Date(at).toLocaleDateString([], { day: 'numeric', month: 'long' });

/** A day as a person says it: today, Monday within the week, else its date. */
export function since(at: string, now: number) {
  const day = new Date(at);
  if (sameDay(day, now)) return 'today';
  return now - day.getTime() < 6 * 24 * 60 * 60_000 ? weekday(day) : monthDay(day);
}

/** A past time on a line of its own: 7:03 PM today, else with its date. */
export function stamp(at: string, now: number) {
  const day = new Date(at);
  return sameDay(day, now) ? clock(day) : `${monthDay(day)}, ${clock(day)}`;
}

/** A coming time as a person says it: 1:00 PM, tomorrow 9:00 AM, Monday 9:00 AM, else its date. */
export function nextAt(iso: string, now: number) {
  const at = new Date(iso);
  const days = Math.round(
    (new Date(at).setHours(0, 0, 0, 0) - new Date(now).setHours(0, 0, 0, 0)) / 86_400_000,
  );
  if (days <= 0) return clock(at);
  if (days === 1) return `tomorrow ${clock(at)}`;
  return `${days < 7 ? weekday(at) : monthDay(at)} ${clock(at)}`;
}
