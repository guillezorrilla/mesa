/** The time of day: 7:03 PM. */
export const clock = (at: string | number | Date) =>
  new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
