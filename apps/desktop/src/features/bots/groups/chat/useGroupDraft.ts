import { useRef } from 'react';
import { useKept } from '@/lib/keptValue';

/** What is typed in the chat `id` of a group and not sent, kept until it is. */
export function useGroupDraft(id: string) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [kept, keep] = useKept(`mesa.bots.group.${id}.draft`);
  const text = kept ?? '';
  const setText = (next: string) => keep(next || undefined);
  return {
    field,
    text,
    setText,
    /** Names the bot `name` first in the message, and gives the field the keyboard. */
    mention: (name: string) => {
      if (!new RegExp(`(^|\\s)@${name}(\\s|$)`, 'i').test(text)) setText(`@${name} ${text}`);
      field.current?.focus();
    },
  };
}
export type GroupDraft = ReturnType<typeof useGroupDraft>;
