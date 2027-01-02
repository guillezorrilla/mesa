import { type BotSaid, MacCallError } from '@mesa/core/phone';
import { startTransition, useActionState } from 'react';
import { haptic } from '@/lib/haptics';
import { outcomeFeel } from '@/lib/outcomeFeel';
import { draftOf } from '../../compose/drafts';
import { useDraft } from '../../compose/useDraft';
import { useMac } from '../../mac/useMac';
import { landed, UNANSWERED } from './saidText';
import { sendAnswered, sendKey } from './sendKeys';

/** What the last words came to: the Mac's answer, or why there is none, and where they were typed. */
export type SayOutcome = { said?: BotSaid; error?: string; slot?: string; text?: string };

/** One send: its text, its key, and `yes` past a guardrail ask. */
export type Words = { text: string; key: string; yes: boolean };

/**
 * Words typed in `what` (a bot, an item, a question) and sent with `ask`. They stay typed, across
 * launches too, until the Mac has them, and the same words sent again go with the same key.
 */
export function useSay(
  what: string,
  ask: (words: Words) => Promise<BotSaid>,
  onSaid: (said: BotSaid) => void,
  /** Whom a text is for: the same one to another is another send. */
  whom: (text: string) => string = () => '',
) {
  const link = useMac();
  const slot = `${link.pairingId}:${what}`;
  const [draft, setDraft] = useDraft(slot);
  const [last, dispatch, pending] = useActionState(
    async (_last: SayOutcome, input: { text: string; yes: boolean }): Promise<SayOutcome> => {
      const { text } = input;
      const to = whom(text);
      const sent = to ? `${slot}:${to}` : slot;
      const key = sendKey(sent, text);
      try {
        const said = await ask({ ...input, key });
        sendAnswered(sent, key);
        haptic(outcomeFeel(said));
        // What was typed meanwhile, on this screen opened again, is the next send.
        if (landed(said) && draftOf(slot).trim() === text) setDraft('');
        onSaid(said);
        return { said, slot, text };
      } catch (error) {
        haptic('error');
        // No answer says nothing of what the Mac did, so the next try is the same send.
        if (error instanceof MacCallError && error.reason !== 'failed')
          return { error: UNANSWERED, slot, text };
        sendAnswered(sent, key);
        return { error: (error as Error).message, slot, text };
      }
    },
    {},
  );
  const typed = draft.trim();
  // A guardrail's ask is for the words it read: Send anyway never takes others past it.
  const same = last.slot === slot && (!typed || typed === last.text);
  const moved =
    last.slot !== slot && (last.said?.status === 'stale' || last.said?.status === 'held');
  return {
    draft,
    setDraft,
    pending,
    outcome: !pending && (same || moved) ? last : {},
    /** Sends the draft, or `text` in its place. */
    say: ({ text = typed, yes = false }: { text?: string; yes?: boolean } = {}) => {
      if (text && !pending) startTransition(() => dispatch({ text, yes }));
    },
  };
}

export type Say = ReturnType<typeof useSay>;
