import type { MachineMoveEnd, MachineMoveUse } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../../askMac';

/** The two ends of a copy, going over to the machine or undoing it, and how each went. */
export function useMoveEnds(props: {
  name: string;
  onOpen: (() => void) | undefined;
  onChanged: () => Promise<void>;
}) {
  const { name, onOpen, onChanged } = props;
  const { mac, changed } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const [use, setUse] = useState<'machine' | 'later'>('machine');
  const [used, setUsed] = useState<MachineMoveUse>();
  const [undone, setUndone] = useState<MachineMoveEnd>();

  const goOver = () =>
    void act(async () => {
      setError(undefined);
      const answer = await askMac(mac, 'machines.moves.use', { name });
      if (!answer.ok) setError(answer.error.message);
      else if (answer.data.failed.length || !onOpen) {
        setUsed(answer.data);
        await onChanged();
      } else onOpen();
      changed(name);
      return undefined;
    });
  const undo = () =>
    void act(async () => {
      setError(undefined);
      const answer = await askMac(mac, 'machines.moves.undo', { name });
      changed(name);
      if (answer.ok) setUndone(answer.data);
      else {
        setError(answer.error.message);
        await onChanged();
      }
      return undefined;
    });
  return { acting, error, use, setUse, used, undone, goOver, undo };
}
