import type { Bot } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { Muted } from '@/components/text/Muted';
import { useBotsContext } from '@/features/bots/useBots';
import { useCommand } from '@/lib/calls/useCommand';
import type { SentPrompt } from '../../selected/prompt/useSessionPrompt';
import { YOU } from './ChatRow';

/** What was typed to a paused bot, at its chat's end until Resume types it. */
export function HeldMessages(props: { sessionId: string; sent?: SentPrompt }) {
  const bot = useBotsContext()?.ofSession(props.sessionId);
  return bot?.paused ? <Held bot={bot} sent={props.sent} /> : null;
}

function Held({ bot, sent }: { bot: Bot; sent?: SentPrompt }) {
  const { data, refresh } = useCommand('bots.show', { name: bot.name });
  // A held prompt stops being one that is sending: what waits has it then.
  const read = useEffectEvent(() => void refresh());
  useEffect(() => {
    if (!sent) read();
  }, [sent]);
  const held = (data?.waiting ?? []).filter(({ kind }) => kind === 'message');
  return held.map((message) => (
    <li
      key={`${message.since} ${message.text}`}
      data-testid="held-message"
      className="flex flex-col items-end gap-1"
    >
      <div className={YOU}>{message.text}</div>
      <Muted size="xs">Waits for Resume</Muted>
    </li>
  ));
}
