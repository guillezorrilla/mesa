import type { Result } from '@mesa/core';
import { startTransition, useActionState, useState } from 'react';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { useCall } from '@/lib/calls/useCommand';
import type { DataOf } from '@/lib/client';

type Change = { pin?: string; unpin?: string };

export function useTaskPins(id: string) {
  const call = useCall();
  const { openNote } = useOpenInObsidian();
  const [open, setOpen] = useState(false);
  // Reopen from disk each time. A cached reply could contain a retired decision.
  const [reply, run, busy] = useActionState(
    (_: Result<DataOf<'tasks.pins'>> | undefined, change: Change) =>
      call('tasks.pins', { id, ...change }),
    undefined,
  );
  const data = reply?.ok ? reply.data : undefined;
  return {
    open,
    toggle: () => {
      if (!open) startTransition(() => run({}));
      setOpen(!open);
    },
    data,
    choices: data?.choices,
    openNote,
    busy,
    error: reply && !reply.ok ? reply.error.message : data?.warning,
    update: (change: Change) => {
      startTransition(() => run(change));
    },
  };
}
