import type { BotMemory } from '@mesa/core';
import { Undo2 } from 'lucide-react';
import { useToast } from '@/components/status/Toast';
import { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/** What the longest line may be (rust/mesa-core/src/bots/note/memory.rs). */
export const FACT_CHARS = 500;

export type ShownLine = BotMemory['lines'][number];

/** The memory of the bot `name`, read again as its sessions go on, and what the person does with it. */
export function useBotMemory(name: string, onChanged: () => Promise<void>) {
  const { data, error, refresh: read } = useCommand('bots.memory', { name });
  useSessionEvents(() => void read());
  const refresh = async () => {
    await Promise.all([read(), onChanged()]);
  };
  const toast = useToast();
  const { change, acting } = useChange(refresh);
  const undo = async (id?: string) => {
    if (await change('bots.memoryUndo', { name, id })) toast('Undone', 'confirmation');
  };
  return {
    data,
    error,
    refresh,
    acting,
    undo,
    /** Each resolves to whether it was saved. */
    add: async (text: string) => !!(await change('bots.remember', { name, text })),
    edit: async ({ number, line }: ShownLine, text: string) =>
      !!(await change('bots.memoryEdit', { name, number, was: line, text })),
    remove: async ({ number, line }: ShownLine) => {
      const gone = await change('bots.forget', { name, number, was: line });
      if (!gone) return;
      toast('Line removed', 'confirmation', {
        label: 'Undo',
        icon: Undo2,
        // By its id, as the bot may have saved a line meanwhile.
        onFollow: () => void undo(gone.change),
      });
    },
  };
}

export type Memory = ReturnType<typeof useBotMemory>;
