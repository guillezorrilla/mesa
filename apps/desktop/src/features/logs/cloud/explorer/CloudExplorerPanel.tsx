import type { CloudAsk, CloudLogEntry } from '@mesa/core';
import { entryGroup, queryFields, serviceRefOf, withOwn } from '@mesa/core/browser';
import { CodeXml, PanelLeftOpen, PanelRightOpen } from 'lucide-react';
import { useState } from 'react';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { ReadingBar } from '@/components/status/ReadingBar';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import type { CloudAsked, CloudFilters } from '@/lib/client/projects/logs';
import { useLatest } from '@/lib/useLatest';
import { clampWidth, type WidthBounds } from '@/lib/window/useKeptWidth';
import { useWindowWidth } from '@/lib/window/useWindowWidth';
import { ClaudePanel } from '../ask/ClaudePanel';
import { useLogAsk } from '../ask/useLogAsk';
import { useCloudCopy } from '../entries/useCloudCopy';
import { useOlderEntries } from '../entries/useOlderEntries';
import { CloudSessionDialogs } from '../session/CloudSessionDialogs';
import { useCloudSession } from '../session/useCloudSession';
import { CloudReadAlert } from '../setup/CloudReadAlert';
import type { EntryActions } from '../types';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { useLogsKept } from '../useLogsKept';
import { SaveViewDialog } from '../views/SaveViewDialog';
import { ExplorerResultsPanel } from './ExplorerResultsPanel';
import { matchingClause } from './explorerQuery';
import { FieldsPanel } from './fields/FieldsPanel';
import { useFieldsPane } from './fields/useFieldsPane';
import { LogSearchField } from './LogSearchField';
import { QueryField } from './QueryField';
import { useExplorerQuery } from './useExplorerQuery';
import { useServiceKinds } from './useServiceKinds';
import { ViewFilterChips } from './ViewFilterChips';

/** The Claude panel's width bounds; its widest is half the window, set when it draws. */
const CLAUDE_WIDTH: WidthBounds = { min: 288, max: 1200, initial: 352, step: 32 };

/**
 * The Explorer (CONTEXT.md, Cloud Logs), shaped like the Cloud Console's Logs Explorer with Claude
 * beside it: the query bar, the fields the entries carry (resizable and hidable, kept), the chips of
 * the clauses the pane wrote, the results, and the Claude panel, whose context is the query, its
 * results and the selected entries. The bar follows the query that ran; one edited and not run yet
 * says so and dims the results, so what shows always matches the query that read it.
 */
export function CloudExplorerPanel(props: {
  filters: CloudFilters;
  conversation: CloudAsk | undefined;
  draft?: string;
  showConversation: boolean;
  onFilters: (filters: CloudFilters) => void;
  onAsked: (asked: CloudAsked) => void;
  onNewConversation: () => void;
  onSession: (id: string) => void;
}) {
  const read = useOptional('logs.gcp', props.filters);
  const { copy, copyText } = useCloudCopy();
  const cloudSession = useCloudSession(props.filters.env, props.onSession);
  const { query, setQuery, ran, written, edited, apply, run, add, setClause, write } =
    useExplorerQuery(props.filters, props.onFilters);
  const pane = useFieldsPane();
  const {
    env,
    services,
    since,
    all,
    projects,
    text,
    severity,
    trace,
    filter,
    fields: facets,
    metric,
  } = props.filters;
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [focus, setFocus] = useState<string>();
  const [keptOpen, keepOpen] = useLogsKept('explorer.claude', false);
  const [open, setOpen] = useState<boolean | undefined>();
  const claude = open ?? (props.showConversation || keptOpen);
  const setClaude = (shown: boolean) => {
    setOpen(shown);
    keepOpen(shown);
  };
  const [editor, setEditor] = useState(false);
  const [claudeKept, keepClaude] = useLogsKept('claude.width', CLAUDE_WIDTH.initial);
  const half = Math.round(useWindowWidth() / 2);
  const claudeBounds = {
    ...CLAUDE_WIDTH,
    max: Math.max(CLAUDE_WIDTH.min, half),
  };
  const claudeWidth = clampWidth(claudeBounds, claudeKept);
  const [draft, setDraft] = useState(props.draft);
  const [saving, setSaving] = useState<CloudFilters>();
  // The last entries read stay while the next query reads, so the panes do not blank.
  const [last, setLast] = useState<CloudLogEntry[]>();
  const entries = read.data?.entries ?? last;
  if (entries !== last) setLast(entries);
  // The pages read, which the results list and the fields pane's context counts share.
  const older = useOlderEntries(entries, props.filters);
  // The range's counts by severity, service and time, from Cloud Monitoring where the query allows.
  const volume = useOptional('logs.volume', props.filters);
  const kinds = useServiceKinds(props.filters.env, volume.data);
  const service = useCloudLogsConfig().gcp?.service;
  const fields = queryFields(older.entries, (ref) => kinds.get(ref) ?? undefined, { service });
  const lastCited = props.conversation?.turns.at(-1)?.cited;
  const cited = new Set(lastCited ?? []);
  const picked = older.entries.filter((entry) => selected.has(entry.id)).map((entry) => entry.id);
  const shown = [...new Set((entries ?? []).map(serviceRefOf))];
  const ask = useLogAsk(
    props.filters,
    props.conversation?.id,
    (asked) => {
      setDraft(undefined);
      props.onAsked(asked);
    },
    shown,
  );
  const onQuestion = (question: string) => {
    setClaude(true);
    return ask.ask(
      picked.length
        ? `About the selected entries ${picked.map((id) => `[${id}]`).join(' ')}: ${question}`
        : question,
    );
  };
  // The rows keep one actions object; what it calls is read from here at the time of the click.
  const latest = useLatest({ add, fix: cloudSession.fix, copy, copyText, setClaude });
  const actions: EntryActions = {
    onSelect: (entry) =>
      setSelected((now) => {
        const next = new Set(now);
        if (!next.delete(entry.id)) next.add(entry.id);
        return next;
      }),
    onShow: (entry) => latest.current.add(matchingClause(entry)),
    onHide: (entry) => latest.current.add(matchingClause(entry), true),
    onAsk: (entry) => {
      setSelected(new Set([entry.id]));
      latest.current.setClaude(true);
      setDraft(`Explain this entry [${entry.id}]`);
    },
    onFix: (entry) => latest.current.fix(entryGroup(entry)),
    onCopy: (entry, format) => latest.current.copy([entry], format),
    onCopyText: (text, what) => latest.current.copyText(text, what),
  };
  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
      <LogSearchField
        filters={props.filters}
        editor={editor}
        busy={ask.busy}
        onSearch={props.onFilters}
        onAsk={onQuestion}
      />
      <div className="flex min-w-0 items-center gap-2">
        <Button
          size="sm"
          variant="outline"
          aria-expanded={editor}
          onClick={() => setEditor(!editor)}
        >
          <CodeXml aria-hidden /> {editor ? 'Hide query' : 'Show query'}
        </Button>
        {!editor && ran && (
          <code title={ran} className="truncate text-xs">
            {ran}
          </code>
        )}
        {!editor && (edited || written) && (
          <span className="shrink-0 text-xs text-state-waiting">Query not run</span>
        )}
        {(text || severity || trace || filter || facets || metric) && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => apply({ env, services, since, all, projects })}
          >
            Clear filters
          </Button>
        )}
        <div className="ml-auto flex shrink-0 items-center gap-1">
          {picked.length > 0 && (
            <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>
              {picked.length} selected · Clear
            </Button>
          )}
          {pane.hidden && (
            <Button size="sm" variant="ghost" onClick={() => pane.setHidden(false)}>
              <PanelLeftOpen aria-hidden /> Fields
            </Button>
          )}
          {!claude && (
            <Button
              size="sm"
              variant="ghost"
              aria-label="Open Claude"
              onClick={() => setClaude(true)}
            >
              <PanelRightOpen aria-hidden /> Claude
            </Button>
          )}
        </div>
      </div>
      {editor && (
        <QueryField
          query={query}
          fields={fields}
          busy={read.busy}
          written={written}
          edited={edited}
          onChange={setQuery}
          onRun={run}
          onWords={write}
        />
      )}
      <ViewFilterChips
        filters={props.filters}
        query={ran}
        onFilters={props.onFilters}
        onQuery={run}
      />
      {read.busy && <ReadingBar />}
      <CloudReadAlert
        error={read.error}
        warnings={read.data?.warnings}
        onRetry={() => void read.refresh()}
      />
      <div
        // One row the height left, each pane scrolling on its own. On a narrow window the side panes
        // give way first and the results keep 24rem, so nothing is wider than the window.
        className="grid min-h-0 min-w-0 flex-1 grid-rows-[minmax(0,1fr)] gap-3"
        style={{
          gridTemplateColumns: [
            pane.hidden ? '' : `minmax(0, ${pane.width}px)`,
            'minmax(min(24rem, 100%), 1fr)',
            claude ? `minmax(0, ${claudeWidth}px)` : '',
          ].join(' '),
        }}
      >
        {!pane.hidden && (
          <div className="relative min-h-0 min-w-0 overflow-hidden rounded-lg border bg-card">
            <FieldsPanel
              entries={older.entries}
              volume={volume.data}
              since={props.filters.since}
              query={ran}
              env={props.filters.env}
              width={pane.width}
              columns={pane.columns}
              onSet={setClause}
              onPin={pane.pin}
              isOpen={pane.isOpen}
              onOpen={pane.setOpen}
              onHide={() => pane.setHidden(true)}
            />
            <ResizeHandle
              label="Resize fields"
              edge="right"
              width={pane.width}
              bounds={pane.bounds}
              keep={480}
              onWidth={pane.setWidth}
            />
          </div>
        )}
        <div className="relative min-h-0 min-w-0 overflow-hidden">
          <ExplorerResultsPanel
            read={entries}
            older={older}
            volume={volume.data}
            busy={read.busy}
            filters={props.filters}
            selected={selected}
            cited={cited}
            focus={focus}
            columns={pane.columns}
            stale={edited}
            actions={actions}
          />
        </div>
        {claude && (
          <div className="relative min-h-0 min-w-0 overflow-hidden rounded-lg border">
            <ResizeHandle
              label="Resize Claude"
              edge="left"
              width={claudeWidth}
              bounds={claudeBounds}
              keep={384 + (pane.hidden ? 0 : pane.width + 12) + 24}
              onWidth={(next) => keepClaude(clampWidth(claudeBounds, next))}
            />
            <ClaudePanel
              filters={props.filters}
              conversation={props.conversation}
              selected={picked}
              ask={ask}
              onQuestion={onQuestion}
              entry={entries?.find((e) => selected.has(e.id))}
              draft={draft}
              onNew={props.onNewConversation}
              onCite={setFocus}
              onApply={run}
              onRunOwn={(own) => apply(withOwn(props.filters, own))}
              onSaveView={(own) => setSaving(withOwn(props.filters, own))}
              onCarry={cloudSession.carry}
              onFix={cloudSession.fixAsk}
              onClose={() => setClaude(false)}
            />
          </div>
        )}
      </div>
      <CloudSessionDialogs session={cloudSession} />
      {saving !== undefined && (
        <SaveViewDialog filters={saving} onDone={() => setSaving(undefined)} />
      )}
    </div>
  );
}
