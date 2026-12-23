/** A limited session's badge: when its limit resets, the time today or the day and time later. */
export function limitLabel(resets: string | undefined, now = new Date()) {
  if (!resets) return 'Limit';
  const at = new Date(resets);
  const time = at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const today = at.toDateString() === now.toDateString();
  const day = at.toLocaleDateString([], { month: 'short', day: 'numeric' });
  return `Limit, resumes ${today ? time : `${day} ${time}`}`;
}
