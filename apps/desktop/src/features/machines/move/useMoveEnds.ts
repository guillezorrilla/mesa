import type { MachineMoveEnd, MachineMoveUse } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** The two ends of a copy, going over to the machine or undoing it, and how each went. */
export function useMoveEnds(props: {
  name: string;
  /** The journal has something new. */
  onChanged: () => Promise<unknown>;
  /** The machine is the one in use, with all that was turned on there. */
  onUsed?: () => void;
}) {
  const { name, onChanged } = props;
  const { mac, changed } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const [used, setUsed] = useState<MachineMoveUse>();
  const [undone, setUndone] = useState<MachineMoveEnd>();

  const goOver = () =>
    void act(async () => {
      setError(undefined);
      const answer = await askMac(mac, 'machines.moves.use', { name });
      changed(name);
      if (!answer.ok) setError(answer.error.message);
      else {
        if (answer.data.failed.length) setUsed(answer.data);
        await onChanged();
        if (!answer.data.failed.length) props.onUsed?.();
      }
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
  return { acting, error, used, undone, goOver, undo };
}
