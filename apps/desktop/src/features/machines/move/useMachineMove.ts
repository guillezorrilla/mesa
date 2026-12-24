import type { MachineMove } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { answered, askMac } from '../askMac';

const LOOK_MS = 1000;

/**
 * The move of this Mac to the machine `name`, as the Mac's journal has it, so a window that was closed
 * finds it again. `copy` runs it, and ends when it ended, with the move when one was begun.
 */
export function useMachineMove(name: string) {
  const { mac, changed } = usePlace();
  const [read, setRead] = useState<{ move?: MachineMove | undefined }>();
  /** Why the first look gave nothing: what was copied before is not known then. */
  const [unread, setUnread] = useState<string>();
  const [copying, setCopying] = useState(false);
  const [error, setError] = useState<string>();
  const look = useCallback(async () => {
    setUnread(undefined);
    const answer = await answered(mac?.look('machines.moves'));
    if (!answer.ok) {
      setUnread(answer.error.message);
      return undefined;
    }
    const open = answer.data.filter((each) => each.to === name && each.state !== 'undone');
    setRead({ move: open.at(-1) });
    return open.at(-1);
  }, [mac, name]);
  useEffect(() => void look(), [look]);
  const busy = copying || !!read?.move?.progress;
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(() => void look(), LOOK_MS);
    return () => clearInterval(timer);
  }, [busy, look]);
  const copy = async (choice: MachineMoveChoice) => {
    if (!mac) return undefined;
    setError(undefined);
    setCopying(true);
    const answer = await askMac(mac, 'machines.moves.copy', { name, ...choice });
    if (!answer.ok) setError(answer.error.message);
    changed(name);
    const move = await look();
    setCopying(false);
    return move;
  };
  return { move: read?.move, loaded: !!read, unread, busy, error, look, copy };
}
