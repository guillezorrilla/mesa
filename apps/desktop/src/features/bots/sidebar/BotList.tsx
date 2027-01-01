import type { Bot, ProjectRow } from '@mesa/core';
import { moveSession } from '@mesa/core/browser';
import { SortableCards } from '@/components/lists/SortableCards';
import type { BotActivity } from '../botActivity';
import { botOrder } from '../places/botOrder';
import { useBotNumbers } from '../places/useBotKeys';
import type { Bots } from '../useBots';
import { BotProjectGroup } from './BotProjectGroup';
import { BotRow } from './BotRow';

/**
 * The rows of `found`: the pinned first, which drag into an order, then the rest in one list or,
 * once the person groups them, under each project. Filtered, every group is open and nothing drags.
 */
export function BotList(props: {
  bots: Bots;
  found: readonly { bot: Bot; activity: BotActivity }[];
  filtered: boolean;
  /** For their labels. */
  projects?: readonly ProjectRow[];
  /** The shown session and the bot it is of. */
  shown?: string;
  open?: Bot;
  onSession: (id: string) => void;
  onArchive?: (id: string) => void;
}) {
  const { bots, found, filtered, open } = props;
  const { places } = bots;
  const numbers = useBotNumbers(bots);
  const order = filtered
    ? botOrder(
        found.map(({ bot }) => bot),
        places.byProject,
      )
    : places.order;
  const activityOf = new Map(found.map(({ bot, activity }) => [bot.id, activity]));
  const row = (bot: Bot, onMove?: (by: 1 | -1) => void) => {
    const activity = activityOf.get(bot.id);
    return (
      activity && (
        <BotRow
          key={bot.id}
          bot={bot}
          bots={bots}
          activity={activity}
          shown={open?.id === bot.id ? props.shown : undefined}
          number={numbers.get(bot.id)}
          onSession={props.onSession}
          onArchive={props.onArchive}
          onMove={onMove}
        />
      )
    );
  };
  const ids = order.pinned.map((bot) => bot.id);
  const reorder = (next: readonly string[]) =>
    places.pin(next.flatMap((id) => order.pinned.find((bot) => bot.id === id)?.name ?? []));
  const sorts = !filtered && ids.length > 1;
  const move = (id: string) => (by: 1 | -1) => {
    const at = ids.indexOf(id) + by;
    if (at >= 0 && at < ids.length) reorder(moveSession(ids, id, at));
  };
  return (
    <>
      {ids.length > 0 && (
        <SortableCards ids={ids} onReorder={reorder}>
          <ul aria-label="Pinned bots" className="space-y-0.5">
            {order.pinned.map((bot) => row(bot, sorts ? move(bot.id) : undefined))}
          </ul>
        </SortableCards>
      )}
      {order.groups.map((group) => {
        const { project, folded } = group;
        const label = projectName(project, props.projects);
        const rows = (
          <ul aria-label={places.byProject ? `Bots of ${label}` : 'Bots'} className="space-y-0.5">
            {group.bots.map((bot) => row(bot))}
          </ul>
        );
        if (!places.byProject) return <div key="all">{rows}</div>;
        return (
          <BotProjectGroup
            key={project ?? ''}
            label={label}
            folded={folded}
            onFold={() => places.toggleFold(project)}
            count={group.bots.length}
            needing={
              group.bots.filter(({ id }) => activityOf.get(id)?.state === 'needs-you').length
            }
          >
            {rows}
          </BotProjectGroup>
        );
      })}
    </>
  );
}

const projectName = (project: string | undefined, projects: readonly ProjectRow[] = []) =>
  project ? (projects.find(({ name }) => name === project)?.label ?? project) : 'No project';
