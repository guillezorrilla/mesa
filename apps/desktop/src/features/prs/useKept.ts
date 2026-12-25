import { useEffect, useEffectEvent, useState } from 'react';
import { useLook } from '@/lib/calls/useCommand';
import type { CallArgs, DataOf } from '@/lib/client';

/**
 * What mesa kept of its last answer, while the next one is read: asked for at once, and with `everyMs`
 * again, as the parts of the new one land in it. It is only to show: when it does not read there is none.
 */
export function useKept<K extends 'prs.kept' | 'prs.showKept'>(
  reading: boolean,
  name: K,
  args: CallArgs<K>[0],
  everyMs?: number,
): DataOf<K> | undefined {
  const look = useLook();
  // By value: a caller passes a fresh object each render.
  const key = JSON.stringify(args);
  const [kept, setKept] = useState<{ key: string; text: string; data: DataOf<K> }>();
  const ask = useEffectEvent(async (isOver: () => boolean) => {
    const result = await look(name, ...([args] as unknown as CallArgs<K>));
    if (isOver() || !result.ok) return;
    const text = JSON.stringify(result.data);
    setKept((last) => (last?.text === text ? last : { key, text, data: result.data }));
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: other arguments are another read.
  useEffect(() => {
    if (!reading) return;
    let over = false;
    const run = () => void ask(() => over);
    run();
    const timer = everyMs && window.setInterval(run, everyMs);
    return () => {
      over = true;
      window.clearInterval(timer);
      setKept(undefined);
    };
  }, [reading, key, everyMs]);
  return reading && kept?.key === key ? kept.data : undefined;
}
