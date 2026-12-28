import { crewTitle, reportedState } from '@mesa/core/browser';
import { AgoTime } from '@/components/figures/AgoTime';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { lastWords, saysNow } from '../../botActivity';
import { type BotSession, useBotsContext } from '../../useBots';
import type { OpenRun } from '../ChatsTab';
import { HomeRow } from './HomeRow';

/** A session of the bot at work on no item in progress, with what it says it is on, which opens it. */
export function WorkingRow({ row, onRun }: { row: BotSession; onRun?: OpenRun }) {
  const bots = useBotsContext();
  const open = () => {
    // A run may be shown in the place of the chat.
    onRun?.(row.id);
    bots?.openView({ kind: 'session', id: row.id });
  };
  return (
    <li>
      <HomeRow
        mark={<StateIcon state={reportedState(row)} />}
        title={row.home ? 'Home chat' : crewTitle(row)}
        note={saysNow(row) ?? (row.automation && row.lastReply ? lastWords(row) : undefined)}
        onClick={open}
      >
        <AgoTime at={row.home ? row.lastState.at : row.startedAt} />
      </HomeRow>
    </li>
  );
}
