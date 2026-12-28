import { crewTitle, doingNow, reportedState } from '@mesa/core/browser';
import { AgoTime } from '@/components/figures/AgoTime';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { type BotSession, useBotsContext } from '../../useBots';
import { HomeRow } from './HomeRow';

/** A session of the bot at work on no item, with what it does now, which opens it. */
export function WorkingRow({ row }: { row: BotSession }) {
  const bots = useBotsContext();
  return (
    <li>
      <HomeRow
        mark={<StateIcon state={reportedState(row)} />}
        title={row.home ? 'Home chat' : crewTitle(row)}
        note={doingNow(row)}
        onClick={() => bots?.openView({ kind: 'session', id: row.id })}
      >
        <AgoTime at={row.startedAt} />
      </HomeRow>
    </li>
  );
}
