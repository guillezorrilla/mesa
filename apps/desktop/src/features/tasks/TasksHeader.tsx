import type { ProjectRow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { RefreshCw, Settings2 } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKER_IDS, TRACKERS } from '@/features/tickets/tracker/trackers';
import { useNow } from '@/lib/time/useNow';
import { InsidePicker } from './scope/InsidePicker';
import { ScopePicker } from './scope/ScopePicker';
import type { TasksFilter } from './scope/useTasksFilter';
import { TicketSettingsDialog } from './TicketSettingsDialog';

/** Tasks' first row: which tracker, the scope in it and what that is narrowed to, Refresh, and the ticket settings. */
export function TasksHeader(props: {
  filter: TasksFilter;
  projects: readonly ProjectRow[];
  readAt: number | undefined;
  busy: boolean;
  onRefresh: () => void;
}) {
  const now = useNow();
  const { filter } = props;
  const { tracker, scope } = filter;
  const [settings, setSettings] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b px-5 py-2.5">
      <h2 className="font-semibold text-xl tracking-tight">Tasks</h2>
      <SegmentedControl
        label="Tracker"
        value={tracker ?? 'all'}
        options={[
          ['all', 'All'] as const,
          ...TRACKER_IDS.map(
            (id) =>
              [
                id,
                <span key={id} title={TRACKERS[id].short} className="block">
                  <TrackerIcon tracker={id} />
                  <span className="sr-only">{TRACKERS[id].short}</span>
                </span>,
              ] as const,
          ),
        ]}
        onChange={(next) => filter.pickTracker(next === 'all' ? undefined : next)}
      />
      <div className="min-w-32 max-w-52 flex-1">
        <ScopePicker filter={filter} />
      </div>
      {tracker && scope && TRACKERS[tracker].inside && (
        <div className="min-w-32 max-w-52 flex-1">
          <InsidePicker key={scope.id} tracker={tracker} scope={scope} filter={filter} />
        </div>
      )}
      <div className="ml-auto flex items-center gap-1">
        <span className="mr-1 hidden whitespace-nowrap @3xl:inline text-muted-foreground text-xs">
          {props.readAt && `Updated ${timeAgo(new Date(props.readAt).toISOString(), now)}`}
        </span>
        <IconButton
          label="Refresh tickets"
          icon={RefreshCw}
          disabled={props.busy}
          onClick={props.onRefresh}
        />
        <IconButton label="Ticket settings" icon={Settings2} onClick={() => setSettings(true)} />
      </div>
      {settings && (
        <TicketSettingsDialog projects={props.projects} onClose={() => setSettings(false)} />
      )}
    </div>
  );
}
