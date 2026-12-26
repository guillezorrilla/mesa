import type { ProviderId, TicketScope } from '@mesa/core';
import { PickerField } from '@/components/controls/PickerField';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import { rememberPick, useRecentPicks } from '@/lib/recentPicks';
import { useScopes } from './useScopes';
import type { PickedScope, TasksFilter } from './useTasksFilter';

type Kind = NonNullable<TicketScope['kind']>;
/** The headings of what a scope holds, in the order they are listed. */
const HEADINGS: Record<Kind, string> = {
  board: 'Boards',
  sprint: 'Sprints',
  cycle: 'Cycles',
  project: 'Projects',
  folder: 'Folders',
  list: 'Lists',
};
const KINDS = Object.keys(HEADINGS) as Kind[];
/** The value of the choice that narrows no further. */
const ALL = '*';

/**
 * Narrows the picked scope once more: a Jira project to a team's board or one of its sprints, a
 * Linear team to a cycle or a project, a ClickUp Space to a Folder or a List.
 */
export function InsidePicker(props: {
  tracker: ProviderId;
  scope: PickedScope;
  filter: TasksFilter;
}) {
  const { scope, filter } = props;
  const { inside } = filter;
  const { inside: label = '' } = TRACKERS[props.tracker];
  const board = inside?.kind === 'board' ? inside : inside?.board;
  const held = useScopes({ within: scope.id });
  // The picked board's sprints; with none picked it is the read above again.
  const sprints = useScopes({ within: board?.id ?? scope.id });
  const scopes = [
    ...(held.trackers[0]?.scopes ?? []),
    ...((board && sprints.trackers[0]?.scopes) ?? []),
  ];
  const parents = new Map(scopes.map((each) => [each.id, each.name]));
  const all = `All of ${scope.name}`;
  return (
    <PickerField
      framed
      compact
      label={label}
      placeholder={`Search ${label.toLowerCase()}`}
      shown={
        inside
          ? { name: inside.name, detail: inside.kind === 'board' ? 'current sprint' : inside.kind }
          : { name: all }
      }
      value={inside?.id ?? ALL}
      groups={[
        { items: [{ value: ALL, name: all }] },
        ...KINDS.map((kind) => ({
          heading: kind === 'sprint' && board ? `Sprints of ${board.name}` : HEADINGS[kind],
          items: scopes
            .filter((each) => each.kind === kind)
            .map((each) => ({
              value: each.id,
              name: each.name,
              detail: kind === 'board' ? 'current sprint' : each.parent && parents.get(each.parent),
            })),
        })),
      ]}
      recent={useRecentPicks('inside')}
      onSearch={held.search}
      note={held.note || (board && sprints.note)}
      onPick={(id) => {
        const next = scopes.find((each) => each.id === id);
        if (next) rememberPick('inside', id);
        filter.pickInside(next, next?.kind === 'sprint' ? board : undefined);
      }}
    />
  );
}
