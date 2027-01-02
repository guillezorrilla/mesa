import type { BotSaid } from '@mesa/core/phone';
import { sendNoteText } from '../../compose/sendNoteText';

/** Whether the words are with the Mac now, so they need not stay typed here. */
export const landed = ({ status }: BotSaid) =>
  status === 'started' || status === 'sent' || status === 'answered' || status === 'held';

/** What became of words to a bot, where the screen does not show it by itself. */
export function saidText(said: BotSaid): string | undefined {
  switch (said.status) {
    case 'held':
      return 'The bot is paused. It gets this when you resume it.';
    case 'stale':
      return 'The item asks something else by now, so this was not sent.';
    case 'ask':
    case 'blocked':
    case 'uncertain':
      return sendNoteText({ status: said.status, reason: said.reason });
    default:
      return undefined;
  }
}

/** Why words to a bot have no answer. Asked again, the Mac does the same send once. */
export const UNANSWERED =
  'Your Mac has not answered. Your text is kept here, and sending it again does not send it twice.';
