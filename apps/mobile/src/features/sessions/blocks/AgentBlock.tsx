import type { PhoneRow } from '@mesa/core/phone';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { HeaderButton } from '@/components/HeaderButton';
import { SessionRow } from '@/components/SessionRow';
import { SwipeRow } from '@/components/SwipeRow';
import type { OnMac } from '../agentRows';
import { rowActions } from '../rowActions';
import { rowTitle } from '../rowTitle';
import { type Group, needsYou, rowLook } from '../sessionState';
import type { Block } from './agentBlocks';
import { CrewSummary } from './CrewSummary';
import { workerState, workersText } from './crewWords';
import { WorkerAsk } from './WorkerAsk';
import { WorkerLine } from './WorkerLine';

type Row = OnMac<PhoneRow>;

/**
 * A session's row, and with workers under it the crew as one block: their states folded on one
 * line or, opened by the chevron, a line each; then what each waiting worker asks. Every row
 * opens its session and swipes to its actions (rowActions).
 */
export function AgentBlock({
  block: { row, workers },
  group,
  place,
  now,
  open,
  onToggle,
  onOpen,
  onMark,
  onArchive,
}: {
  block: Block<Row>;
  /** The group it is listed in, its most urgent member's. */
  group: Group;
  /** Where it runs, as its row says it (placeOf). */
  place: string[];
  now: number;
  open: boolean;
  onToggle: () => void;
  onOpen: (row: Row) => void;
  onMark: (row: Row, unread: boolean) => void;
  onArchive: (row: Row) => void;
}) {
  const actionsOf = (each: Row) =>
    rowActions(each, {
      mark: (unread) => onMark(each, unread),
      archive: () => onArchive(each),
    });
  const crewed = workers.length > 0;
  return (
    <>
      <SwipeRow actions={actionsOf(row)}>
        <SessionRow
          row={row}
          title={rowTitle(row.title)}
          details={crewed ? [...place, workersText(workers.length)] : place}
          look={rowLook({ state: workerState(row), unread: row.unread }, group)}
          now={now}
          onPress={() => onOpen(row)}
          actions={actionsOf(row)}
          trailing={
            crewed ? (
              <HeaderButton
                icon={open ? ChevronDown : ChevronRight}
                label={open ? 'Fold the workers' : 'Show the workers'}
                expanded={open}
                onPress={onToggle}
              />
            ) : undefined
          }
        />
      </SwipeRow>
      {crewed && !open ? <CrewSummary workers={workers} onPress={onToggle} /> : null}
      {open
        ? workers.map((worker, index) => (
            <SwipeRow key={worker.id} actions={actionsOf(worker)}>
              <WorkerLine
                row={worker}
                parentProject={row.project}
                last={index === workers.length - 1}
                onPress={() => onOpen(worker)}
                actions={actionsOf(worker)}
              />
            </SwipeRow>
          ))
        : null}
      {workers
        .filter((worker) => needsYou(worker.state))
        .map((worker) => (
          <WorkerAsk key={worker.id} row={worker} onPress={() => onOpen(worker)} />
        ))}
    </>
  );
}
