import type { BotGroup } from '@mesa/core';
import { Send } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** Says something in the group: to its lead, one bot or everyone. Refused, it stays typed here. */
export function GroupComposer(props: {
  group: BotGroup;
  bots: Bots;
  onPosted: () => Promise<void>;
}) {
  const { group, bots } = props;
  const run = useRun();
  const { act, acting } = useAct();
  const [text, setText] = useState('');
  const [picked, setTo] = useState('');
  // The bot picked may have left the group since.
  const to = picked === 'everyone' || group.members.includes(picked) ? picked : '';
  const few = group.members.length < 2;
  const off = bots.off ?? (few ? 'It has fewer than 2 bots left. Add one in its settings.' : '');
  const send = () =>
    void act(async () => {
      if (!text.trim() || off) return undefined;
      const posted = await run('bots.groupPost', { id: group.id, text, to: to || undefined });
      if (!posted) return undefined;
      setText('');
      await props.onPosted();
      return undefined;
    });
  return (
    <form
      className="mx-auto w-full max-w-3xl shrink-0 space-y-2 border-t px-4 py-3"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      <Textarea
        aria-label="Message"
        placeholder={off || `Message ${group.name}`}
        rows={2}
        className="max-h-48 min-h-16 resize-none"
        value={text}
        maxLength={8000}
        disabled={Boolean(off)}
        onChange={({ target }) => setText(target.value)}
        onKeyDown={(event) => {
          // An input method's Enter takes its word, and sends nothing.
          if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          send();
        }}
      />
      <div className="flex items-center justify-between gap-2">
        <div className="w-52 min-w-0">
          <NativeSelect
            size="sm"
            aria-label="To"
            value={to}
            onChange={({ target }) => setTo(target.value)}
          >
            <NativeSelectOption value="">
              To the lead{group.lead ? `, ${botLabel(group.lead)}` : ''}
            </NativeSelectOption>
            <NativeSelectOption value="everyone">To everyone</NativeSelectOption>
            {group.members
              .filter((name) => name !== group.lead)
              .map((name) => (
                <NativeSelectOption key={name} value={name}>
                  To {botLabel(name)}
                </NativeSelectOption>
              ))}
          </NativeSelect>
        </div>
        <Button type="submit" size="sm" disabled={acting || !text.trim() || Boolean(off)}>
          <Send aria-hidden /> Send
        </Button>
      </div>
    </form>
  );
}
