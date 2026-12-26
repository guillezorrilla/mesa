import type { CloudErrorGroup, CloudLogEntry } from '@mesa/core';
import { occurrenceRuns } from '@mesa/core/browser';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { useNow } from '@/lib/time/useNow';
import { clockTime, dayTime } from '../../shared/logLines';
import { MessagePanel } from '../entries/MessagePanel';
import { RepeatRun } from '../entries/RepeatRun';
import { useOlderEntries } from '../entries/useOlderEntries';

/** How many occurrences each read brings. */
const PAGE = 50;

/** One occurrence: its time and its message (MessagePanel). */
function Occurrence(props: { entry: CloudLogEntry }) {
  return (
    <div className="grid grid-cols-[4.25rem_minmax(0,1fr)] gap-2">
      <span className="text-muted-foreground tabular-nums">{clockTime(props.entry.time)}</span>
      <MessagePanel message={props.entry.message} />
    </div>
  );
}

/**
 * An error group's occurrences (CONTEXT.md, Cloud Logs): read from Logging with the group's filter
 * newest first, identical neighbours as one run (RepeatRun), "Showing n of
 * count", Load older for the next 50 before the oldest shown (useOlderEntries).
 */
export function ErrorOccurrencesPanel(props: { group: CloudErrorGroup; filters: CloudFilters }) {
  const now = useNow();
  const query = { ...props.filters, limit: PAGE };
  const first = useOptional('logs.gcp', query);
  const older = useOlderEntries(first.data?.entries, query, PAGE);
  const runs = occurrenceRuns(older.entries);
  if (!older.entries.length)
    return (
      <Muted size="xs">
        {first.busy ? 'Reading occurrences' : 'No occurrences read in this range'}
      </Muted>
    );
  return (
    <div className="grid gap-2">
      <ol aria-label="Occurrences" className="grid gap-2 font-mono text-[11.5px] leading-5">
        {runs.map((run) => (
          <RepeatRun
            key={run.entries[0]?.id}
            {...run}
            className="ml-[4.75rem]"
            row={(entry) => <Occurrence key={entry.id} entry={entry} />}
          />
        ))}
      </ol>
      <div className="flex flex-wrap items-center gap-2 font-sans">
        <Muted size="xs">
          Showing {older.entries.length.toLocaleString()} of {props.group.count.toLocaleString()},
          back to {dayTime(older.entries.at(-1)?.time ?? null, now)}
        </Muted>
        {!older.end && (
          <Button
            size="sm"
            variant="ghost"
            className="h-7"
            disabled={older.busy}
            onClick={() => void older.loadOlder()}
          >
            {older.busy ? 'Reading' : 'Load older'}
          </Button>
        )}
      </div>
    </div>
  );
}
