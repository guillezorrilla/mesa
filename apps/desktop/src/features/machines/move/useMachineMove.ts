import type { MachineMove } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { NO_ANSWER } from '../machineWords';

const LOOK_MS = 1000;

/**
 * The move of this Mac to the machine `name`, as the Mac's journal has it, so a window that was closed
 * finds it again. `copy` runs it, and ends when it ended, with the move when one was begun.
 */
export function useMachineMove(name: string) {
  const { mac, changed } = usePlace();
  const [read, setRead] = useState<{ move?: MachineMove; error?: string }>();
  const [copying, setCopying] = useState(false);
  const [error, setError] = useState<string>();
  const look = useCallback(async () => {
    const answer = await mac?.call('machines.moves').catch(() => undefined);
    if (!answer?.ok) {
      setRead((last) => ({
        ...last,
        error: answer?.error.message ?? NO_ANSWER,
      }));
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
    const answer = await mac
      .call('machines.moves.copy', { name, ...choice })
      .catch(() => undefined);
    if (!answer?.ok) setError(answer?.error.message ?? NO_ANSWER);
    changed(name);
    const move = await look();
    setCopying(false);
    return move;
  };
  return { ...read, loaded: !!read, busy, error, look, copy };
}
