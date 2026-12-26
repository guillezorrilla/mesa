import type { CloudErrorGroup } from '@mesa/core';
import { groupKey } from '@mesa/core/browser';
import { RefreshCw, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { useOptional } from '@/lib/calls/useCommand';
import type { CloudAsked, CloudFilters } from '@/lib/client/projects/logs';
import { cn } from '@/lib/utils';
import { AskAnswerPanel } from '../ask/AskAnswerPanel';
import { ProdAskDialog } from '../ask/ProdAskDialog';
import { useLogAsk } from '../ask/useLogAsk';
import { useDeploys } from '../deploys/useDeploys';
import { CloudSessionDialogs } from '../session/CloudSessionDialogs';
import { useCloudSession } from '../session/useCloudSession';
import { CloudReadAlert } from '../setup/CloudReadAlert';
import { useLogsKept } from '../useLogsKept';
import { CloudErrorGroupRow } from './CloudErrorGroupRow';
import { ErrorDetailPanel } from './ErrorDetailPanel';
import { ErrorsSkeleton } from './ErrorsSkeleton';
import { ErrorsStatus } from './ErrorsStatus';
import { ERROR_SORTS, type ErrorSort, errorItems, relatedOf } from './errorOrder';
import { IncidentPanel } from './IncidentPanel';

const SUMMARISE =
  "Summarise this range's errors as incidents in a few lines: for each, what fails, which services, since when and its likely origin, citing one entry each.";

/**
 * Errors (CONTEXT.md, Cloud Logs), master and detail filling the tab: incidents and the groups in
 * none on the left, sorted by count, newest or biggest rise, New only on demand, Summarise and
 * Refresh; the selection's detail on the right (ErrorDetailPanel); each pane scrolls on its own. While a
 * read runs, the last result stays, dimmed, under a status line with Cancel; the first read shows
 * skeleton rows.
 */
export function CloudErrorsPanel(props: {
  filters: CloudFilters;
  /** Names the read in the status line: its projects and env. */
  reading: string;
  onAsked: () => void;
  onExplore: (query: CloudFilters, group: CloudErrorGroup) => void;
  onSession: (id: string) => void;
}) {
  const errors = useOptional('logs.errors', props.filters);
  const deploys = useDeploys(props.filters);
  // Kept per profile: the sort, New only and the group open come back after a restart.
  const [keptSort, setSort] = useLogsKept<ErrorSort>('errors.sort', 'count');
  const sort: ErrorSort = ERROR_SORTS.includes(keptSort) ? keptSort : 'count';
  const [newOnly, setNewOnly] = useLogsKept('errors.newOnly', false);
  const [selected, setSelected] = useLogsKept<string | undefined>('errors.selected', undefined);
  const [summary, setSummary] = useState<CloudAsked>();
  const [cancelled, setCancelled] = useState<string>();
  const cloudSession = useCloudSession(props.filters.env, props.onSession);
  const summarise = useLogAsk({ ...props.filters, severity: 'error' }, undefined, setSummary);
  // The last result stays shown, dimmed, while another reads (or after Cancel).
  const readKey = JSON.stringify(props.filters);
  const [last, setLast] = useState(errors.data);
  if (errors.data && errors.data !== last && cancelled !== readKey) setLast(errors.data);
  const shown = cancelled === readKey ? last : (errors.data ?? last);
  const waiting = errors.busy && cancelled !== readKey;
  const stale = waiting && shown !== errors.data;
  const groups = shown?.groups;
  const incidents = shown?.incidents;
  const byKey = new Map((groups ?? []).map((g) => [groupKey(g), g]));
  const items = errorItems(byKey, incidents ?? [], sort, newOnly);
  const first = items[0];
  const chosenKey =
    selected &&
    items.some((item) =>
      item.kind === 'group'
        ? item.key === selected
        : item.members.some((member) => member.key === selected),
    )
      ? selected
      : first?.kind === 'incident'
        ? first.incident.origin
        : first?.key;
  const chosen = chosenKey ? byKey.get(chosenKey) : undefined;
  const related = chosenKey ? relatedOf(chosenKey, incidents ?? [], byKey) : [];
  const refresh = () => {
    setCancelled(undefined);
    void errors.refresh();
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      {waiting && (
        <ErrorsStatus
          what={`Reading and grouping ${props.reading} errors`}
          onCancel={() => {
            setCancelled(readKey);
            errors.forget();
          }}
        />
      )}
      <CloudReadAlert error={errors.error} warnings={shown?.warnings} onRetry={refresh} />
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(22rem,30rem)_minmax(0,1fr)] overflow-hidden rounded-lg border bg-card">
        <section aria-label="Errors list" className="flex min-h-0 flex-col border-r">
          <div className="flex h-11 shrink-0 items-center gap-2 border-b px-3 [&_[data-slot=native-select-wrapper]]:w-auto">
            <NativeSelect
              aria-label="Sort errors"
              size="sm"
              className="text-xs"
              value={sort}
              onChange={(event) => setSort(event.currentTarget.value as ErrorSort)}
            >
              <NativeSelectOption value="count">Most errors</NativeSelectOption>
              <NativeSelectOption value="newest">Newest</NativeSelectOption>
              <NativeSelectOption value="rise">Biggest rise</NativeSelectOption>
            </NativeSelect>
            <Label className="gap-1.5 text-xs font-normal text-muted-foreground">
              <Switch checked={newOnly} onCheckedChange={setNewOnly} /> New only
            </Label>
            <Button
              size="sm"
              variant="ghost"
              className="ml-auto h-7"
              disabled={summarise.busy || !groups?.length}
              onClick={() => void summarise.ask(SUMMARISE)}
            >
              <Sparkles aria-hidden /> {summarise.busy ? 'Summarising' : 'Summarise'}
            </Button>
            <IconButton label="Refresh" icon={RefreshCw} onClick={refresh} />
          </div>
          {summary && (
            <section
              aria-label="Summary"
              className="shrink-0 border-b bg-state-working/[0.04] px-4 py-3"
            >
              <AskAnswerPanel answer={summary.answer} cited={summary.cited} />
            </section>
          )}
          <div
            className={cn(
              'min-h-0 flex-1 overflow-y-auto transition-opacity',
              stale && 'opacity-50',
            )}
          >
            {!shown ? (
              waiting ? (
                <ErrorsSkeleton part="list" />
              ) : (
                <CenteredState message="Choose Refresh to read error groups for this time range." />
              )
            ) : items.length ? (
              <ul aria-label="Error groups" className="divide-y">
                {items.map((item) =>
                  item.kind === 'incident' ? (
                    <IncidentPanel
                      key={item.incident.id}
                      incident={item.incident}
                      members={item.members}
                      selected={chosenKey}
                      deploys={deploys}
                      onSelect={setSelected}
                    />
                  ) : (
                    <li key={item.key}>
                      <CloudErrorGroupRow
                        group={item.group}
                        selected={chosenKey === item.key}
                        deploys={deploys}
                        onSelect={() => setSelected(item.key)}
                      />
                    </li>
                  ),
                )}
              </ul>
            ) : (
              <CenteredState
                message={
                  newOnly
                    ? 'No new errors in this range. Turn off New only to see recurring errors.'
                    : 'No errors in this range. Choose a longer time range or another environment.'
                }
              />
            )}
          </div>
        </section>
        <div className={cn('min-h-0 overflow-y-auto transition-opacity', stale && 'opacity-50')}>
          {chosen ? (
            <ErrorDetailPanel
              key={chosenKey}
              group={chosen}
              related={related}
              filters={props.filters}
              deploys={deploys}
              onSelect={setSelected}
              onAsked={props.onAsked}
              onCarry={cloudSession.carry}
              onFix={cloudSession.fix}
              onExplore={(query) => {
                setSelected(chosenKey);
                props.onExplore(query, chosen);
              }}
            />
          ) : waiting && !shown ? (
            <ErrorsSkeleton part="detail" />
          ) : (
            <CenteredState
              message={
                items.length
                  ? 'Select an error group to see its details.'
                  : 'Error details appear here when the list has results.'
              }
            />
          )}
        </div>
      </div>
      <CloudSessionDialogs session={cloudSession} />
      {summarise.confirming && (
        <ProdAskDialog
          projects={summarise.confirming}
          onConfirm={() => void summarise.confirm()}
          onCancel={summarise.cancel}
        />
      )}
    </div>
  );
}
