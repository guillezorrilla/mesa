/** A time of day in the person's own form, to the minute. */
export const clock = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
