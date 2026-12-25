import { useEffect, useState } from 'react';

const BEAT_MS = 300;

/** How many of `done` steps show as done: one more each beat, so one that ended between two looks is seen at work too. */
export function useBeats(done: number) {
  const [shown, setShown] = useState(done);
  if (shown > done) setShown(done);
  useEffect(() => {
    if (shown >= done) return;
    const beat = window.setTimeout(() => setShown(shown + 1), BEAT_MS);
    return () => window.clearTimeout(beat);
  }, [shown, done]);
  return shown;
}
