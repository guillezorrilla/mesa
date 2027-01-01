import { useEffect, useEffectEvent, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** How long a silence ends what was said. */
export const PAUSE_MS = 1_800;
/** How long it listens to nothing before it starts afresh, as a microphone may have been changed. */
const FRESH_MS = 60_000;
/** An end this soon, this many times in a row, is no silence but a fault. */
const SOON_MS = 1_500;
const FAULTS = 3;

/** While `on`, listens with the microphone; `onSaid` gets what was said once there is a pause. */
export function useListening(
  on: boolean,
  handlers: { onSaid: (text: string) => void; onFailed: (why: string) => void },
) {
  const { voice } = usePlatform();
  /** What was heard so far; undefined until the microphone is on. */
  const [heard, setHeard] = useState<string>();
  const [round, setRound] = useState({ count: 0, faults: 0 });
  const said = useEffectEvent((text: string) => handlers.onSaid(text));
  const failed = useEffectEvent((why: string) => handlers.onFailed(why));
  // biome-ignore lint/correctness/useExhaustiveDependencies: `round` only asks to listen again.
  useEffect(() => {
    if (!on) return;
    let over = false;
    let stop: (() => void) | undefined;
    let text = '';
    const started = Date.now();
    const again = (faults: number) => setRound(({ count }) => ({ count: count + 1, faults }));
    const fresh = window.setInterval(() => !text && again(0), FRESH_MS);
    voice
      .listen({
        heard: (next) => {
          if (over) return;
          text = next;
          setHeard(next);
        },
        ended: (why) => {
          if (over) return;
          if (text.trim()) return said(text);
          const faults = Date.now() - started < SOON_MS ? round.faults + 1 : 0;
          if (faults < FAULTS) again(faults);
          else failed(why ?? 'The microphone stopped.');
        },
      })
      .then(
        (end) => {
          if (over) return end();
          stop = end;
          setHeard((last) => last ?? '');
        },
        (error) => !over && failed(error instanceof Error ? error.message : String(error)),
      );
    return () => {
      over = true;
      window.clearInterval(fresh);
      stop?.();
      setHeard(undefined);
    };
  }, [on, round.count, voice]);
  useEffect(() => {
    if (!on || !heard?.trim()) return;
    const pause = window.setTimeout(() => said(heard), PAUSE_MS);
    return () => window.clearTimeout(pause);
  }, [on, heard]);
  return heard;
}
