import type { TicketScope } from '@mesa/core';
import { PickerField } from '@/components/controls/PickerField';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import { rememberPick, useRecentPicks } from '@/lib/recentPicks';
import { useScopes } from './useScopes';
import type { TasksFilter } from './useTasksFilter';

/** The value of the choice that narrows to nothing. */
const ALL = '*';

/** How a scope reads in a list: its key, or its site where the tracker has several. */
const row = (scope: TicketScope) => ({
  value: scope.id,
  name: scope.name,
  detail: scope.key ?? scope.site,
  search: [scope.name, scope.key, scope.site].filter(Boolean).join(' '),
});

/** Narrows Tasks to one Jira project, GitHub repo, ClickUp Space or Linear team. */
export function ScopePicker({ filter }: { filter: TasksFilter }) {
  const { tracker, scope, view } = filter;
  const { trackers, note, search } = useScopes(tracker ? { tracker } : {});
  const all = tracker ? `All ${TRACKERS[tracker].scopes}` : 'All trackers';
  return (
    <PickerField
      framed
      compact
      label="Scope"
      placeholder={`Search ${tracker ? TRACKERS[tracker].scopes : 'projects, repos, Spaces and teams'}`}
      shown={view ? { name: 'As the view says' } : scope ? { name: scope.name } : { name: all }}
      value={view ? '' : (scope?.id ?? ALL)}
      groups={[
        { items: [{ value: ALL, name: all }] },
        ...trackers.map((entry) => ({
          heading: TRACKERS[entry.tracker].scopes,
          items: entry.scopes.map((each) => ({
            ...row(each),
            icon: <TrackerIcon tracker={entry.tracker} className="size-3.5" />,
          })),
        })),
      ]}
      recent={useRecentPicks('scope')}
      onSearch={search}
      note={note}
      onPick={(id) => {
        const of = trackers.find((entry) => entry.scopes.some((each) => each.id === id));
        if (!of) {
          if (tracker) filter.pickScope(tracker, undefined);
          else filter.pickTracker(undefined);
          return;
        }
        rememberPick('scope', id);
        filter.pickScope(
          of.tracker,
          of.scopes.find((each) => each.id === id),
        );
      }}
    />
  );
}
