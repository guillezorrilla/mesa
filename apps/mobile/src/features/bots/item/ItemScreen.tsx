import { Suspense } from 'react';
import { BusyScreen } from '@/components/BusyScreen';
import { useOnFocus } from '@/lib/useOnFocus';
import { useRepeatWhileActive } from '@/lib/useRepeatWhileActive';
import { useMacRead } from '../../mac/useMacRead';
import { ItemView } from './ItemView';

/** How often an open item is read again: its bot works on while the person reads. */
const EVERY_MS = 15_000;

/** One item of a bot, read from its Mac and kept current while it shows. */
export function ItemScreen({ id, mac, need }: { id: string; mac: string; need?: string }) {
  const { answer, again } = useMacRead({ method: 'bot-item', id });
  useOnFocus(again);
  useRepeatWhileActive(EVERY_MS, again);
  return (
    <Suspense fallback={<BusyScreen label="Reading the item..." />}>
      <ItemView read={answer} mac={mac} need={need} onChange={again} />
    </Suspense>
  );
}
