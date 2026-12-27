import type { Result } from '@mesa/core';
import { startTransition, useActionState, useState } from 'react';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { useCall, useCommandWhen } from '@/lib/calls/useCommand';
import type { DataOf } from '@/lib/client';

type Change = { pin?: string; unpin?: string };

export function useTaskPins(id: string) {
  const call = useCall();
  const { openNote } = useOpenInObsidian();
  const [open, setOpen] = useState(false);
  const vault = useCommandWhen(open, 'vault.list');
  // Reopen from disk each time. A cached reply could contain a retired decision.
  const [reply, run, busy] = useActionState(
    (_: Result<DataOf<'tasks.pins'>> | undefined, change: Change) =>
      call('tasks.pins', { id, ...change }),
    undefined,
  );
  const data = reply?.ok ? reply.data : undefined;
  const choices = vault.data?.items.filter(
    (item) =>
      item.project === data?.project &&
      item.path.startsWith('wiki/decisions/') &&
      item.kind === 'markdown' &&
      !item.supersededBy &&
      !item.unavailable &&
      !data?.pins.some((p) => p.path === item.path && p.text),
  );
  return {
    open,
    toggle: () => {
      if (!open) startTransition(() => run({}));
      setOpen(!open);
    },
    data,
    choices,
    openNote,
    busy,
    error: reply && !reply.ok ? reply.error.message : undefined,
    update: (change: Change) => {
      if (!change.pin && !change.unpin) void vault.refresh();
      startTransition(() => run(change));
    },
  };
}
