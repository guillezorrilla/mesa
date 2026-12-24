import type { GuardrailCheck } from '@mesa/core';
import { useState } from 'react';
import { type Message, said } from '@/components/status/Toast';
import { guardrailOf } from '@/features/sessions/dialogs/GuardrailDialog';
import { reviewOutcome } from '@/features/sessions/diff/reviewOutcome';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';

/** What goes to the agent: a comment by its id, or a check's log. */
export type ToSend = { comment: string } | { log: string };

const keyOf = (what: ToSend) => ('log' in what ? `log ${what.log}` : `comment ${what.comment}`);

/**
 * Sends `session`'s agent a comment or a failing check's log of pull request `number`; a guardrail ask
 * waits in `ask` for the person's yes. `sent` says what already went.
 */
export function useSendToAgent(session: string, number: number) {
  const call = useCall();
  const { act, acting } = useAct();
  const [done, setDone] = useState<readonly string[]>([]);
  const [ask, setAsk] = useState<{ check: GuardrailCheck; what: ToSend }>();
  const send = (what: ToSend, yes = false) =>
    act(async (): Promise<Message | undefined> => {
      const result = await call('prs.send', { session, number, ...what, yes });
      const check = result.ok ? undefined : guardrailOf(result.error);
      if (check?.verdict === 'ask' && !yes) {
        setAsk({ check, what });
        return undefined;
      }
      setAsk(undefined);
      if (!result.ok) return { text: result.error.message, tone: 'alert' };
      const noun = 'log' in what ? 'The log' : 'The comment';
      if (result.data.status !== 'delivered') return reviewOutcome(result.data, noun).message;
      setDone((all) => [...all, keyOf(what)]);
      return said(
        result.data.already ? `${noun} was sent before` : `${noun} is with the agent`,
        result.data,
      );
    });
  return {
    send,
    acting,
    sent: (what: ToSend) => done.includes(keyOf(what)),
    ask,
    cancelAsk: () => setAsk(undefined),
  };
}

export type SendToAgent = ReturnType<typeof useSendToAgent>;
