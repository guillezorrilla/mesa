import { crewTitle, reportedState } from '@mesa/core/browser';
import { AgoTime } from '@/components/figures/AgoTime';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { atWork, lastWords, saysNow } from '../../botActivity';
import { checkWords, inTrouble } from '../../checkResult';
import { type BotSession, useBotsContext } from '../../useBots';
import type { OpenRun } from '../ChatsTab';
import { HomeRow } from './HomeRow';

/** A session of the bot on no item, with what it is on or, at rest, its last words, which opens it. */
export function WorkingRow({ row, onRun }: { row: BotSession; onRun?: OpenRun }) {
  const bots = useBotsContext();
  const rests = !atWork(row);
  const open = () => {
    // A run may be shown in the place of the chat.
    onRun?.(row.id);
    bots?.openView({ kind: 'session', id: row.id });
  };
  return (
    <li>
      <HomeRow
        mark={<StateIcon state={rests && inTrouble(row.checked) ? 'failed' : reportedState(row)} />}
        title={row.home ? 'Home chat' : crewTitle(row)}
        note={
          saysNow(row) ??
          (rests ? checkWords(row.checked) : undefined) ??
          ((row.automation || rests) && row.lastReply ? lastWords(row) : undefined)
        }
        onClick={open}
      >
        <AgoTime at={row.home || (rests && !row.automation) ? row.lastState.at : row.startedAt} />
      </HomeRow>
    </li>
  );
}
