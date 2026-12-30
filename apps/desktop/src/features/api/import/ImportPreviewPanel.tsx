import type { ApiImportAction } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { HandoffChanges } from '../sharing/HandoffChanges';
import { HandoffReviewPanel } from '../sharing/HandoffReviewPanel';
import { ImportDiff } from './ImportDiff';
import { count } from './review';
import type { ImportState } from './useImport';

type BulkAction = ApiImportAction | 'mixed';
type Summary = NonNullable<ImportState['summaries']>[number];
type Row = Summary['groups'][number]['rows'][number];

const bulkLabel = 'Apply to all';
const actions = [
  ['copy', 'Copy'],
  ['skip', 'Skip'],
  ['merge', 'Merge'],
  ['replace', 'Replace'],
] as const;
const handoffActions = actions.slice(0, 3);

function PreviewRow({
  row,
  globals,
  file,
  folded,
  similar,
  handoff,
  pick,
  planning,
  accepted,
  accept,
}: Pick<Summary, 'pick' | 'planning' | 'accepted' | 'accept'> & {
  row: Row;
  globals: boolean;
  file: string;
  folded: boolean;
  similar: string[];
  handoff: boolean;
}) {
  const { item, name, matchKind, target, action } = row;

  return (
    <div className="grid gap-1">
      <div className="flex flex-wrap items-center gap-2">
        <div className="mr-auto min-w-0">
          <strong>{item.name.trim() || 'Untitled'}</strong>
          <p className="text-muted-foreground text-xs">
            {'requests' in item ? 'Collection' : globals ? 'Globals' : 'Environment'},{' '}
            {count(item.variables.length, 'variable')}
          </p>
        </div>
        <SegmentedControl<ApiImportAction>
          className="max-w-full flex-wrap"
          label={`Import ${item.name} from ${file}`}
          options={target ? (handoff ? handoffActions : actions) : actions.slice(0, 2)}
          value={action}
          disabled={planning}
          onChange={(choice) => pick([item.id], choice)}
        />
      </div>
      {target && (
        <p className="text-xs">
          {matchKind === 'postmanId' ? 'Same Postman ID' : 'Same name only'} as {target.name} (
          {count(target.variables.length, 'variable')}
          {'requests' in target && `, ${count(target.requests.length, 'request')}`}).
        </p>
      )}
      {target && !handoff && (
        <FoldGroup name={`Compare with ${target.name}`} folded>
          <ImportDiff item={item} target={target} requestIds={row.requestIds} />
        </FoldGroup>
      )}
      {row.changes && (
        <HandoffChanges
          name={name}
          changes={row.changes}
          accepted={accepted[item.id] ?? []}
          accept={(ids) => accept(item.id, ids)}
        />
      )}
      {similar.length > 0 && (
        <Button
          type="button"
          className="h-auto max-w-full justify-self-start whitespace-normal text-left"
          size="sm"
          variant="ghost"
          disabled={planning}
          onClick={() => pick(similar, action)}
        >
          Apply {action} to {similar.length} other {matchKind === 'postmanId' ? 'ID' : 'name'}{' '}
          {similar.length === 1 ? 'match' : 'matches'}
        </Button>
      )}
      {matchKind === 'backend' && (
        <p className="text-xs">
          A backend draft uses this name. Copy or skip to keep its checkout link intact.
        </p>
      )}
      {matchKind === 'ambiguous' && (
        <p className="text-xs">Multiple matches. Replacement unavailable.</p>
      )}
      {row.additions && !handoff && (
        <p className="text-xs">
          Add {count(row.additions.requests.length, 'request')} and{' '}
          {count(row.additions.variables.length, 'variable')} to {name}. Existing names, IDs and
          variable keys stay unchanged.
        </p>
      )}
      {action !== 'skip' && action !== 'merge' && name !== item.name && (
        <p className="text-xs">
          {action === 'copy' ? 'Copy' : 'Replace'} as {name}
        </p>
      )}
      {'requests' in item && (
        <FoldGroup name={count(item.requests.length, 'request')} folded={folded}>
          <ul className="max-h-52 overflow-auto">
            {item.requests.map((r, i) => (
              <li key={r.id} className="py-1">
                <span className="mr-2 font-mono text-xs">{r.method}</span>
                {r.name}
                {row.outcomes?.[i]?.status === 'Skipped' && ' (skip)'}
                {r.auth === 'blocked' && ' (relink authorization)'}
                {row.outcomes?.[i]?.script && (
                  <p className="text-xs text-muted-foreground">{row.outcomes[i]?.script}</p>
                )}
              </li>
            ))}
          </ul>
        </FoldGroup>
      )}
    </div>
  );
}

export function ImportPreviewPanel({
  groups,
  draft,
  report,
  replaced,
  pick,
  planning,
  setAll,
  fileCount,
  workspace,
  accepted,
  accept,
}: Summary) {
  const rows = groups.flatMap((g) => g.rows);
  const first = rows[0]?.action;
  const matches = groups.flatMap((g) => (g.data?.handoff ? [] : g.rows.filter((r) => r.target)));
  return (
    <>
      <div aria-live="polite" className="rounded-md bg-panel p-3 tabular-nums">
        <p className="font-medium">{report.counts}</p>
        <p className="text-muted-foreground text-xs">
          {fileCount ? count(fileCount, 'file') : 'Pasted definition'},{' '}
          {count(draft.warnings.length, 'warning')}
        </p>
      </div>
      {rows.length > 1 && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-auto">{bulkLabel}</span>
          <SegmentedControl<BulkAction>
            className="max-w-full flex-wrap"
            label={bulkLabel}
            options={
              !groups.some((g) => g.data?.handoff) && rows.some((row) => row.target)
                ? actions
                : actions.slice(0, 2)
            }
            value={rows.every((r) => r.action === first) ? first : 'mixed'}
            disabled={planning}
            onChange={(action) => {
              if (action !== 'mixed') setAll(action);
            }}
          />
        </div>
      )}
      {replaced > 0 && (
        <Notice tone="warning" title={`Replace ${count(replaced, 'existing draft')}?`}>
          Replacement overwrites the entire definition, including local edits. New items are copied.
          Undo before editing imported items, reloading or leaving API Studio.
        </Notice>
      )}
      <div className="divide-y rounded-md border px-3">
        {groups.map(({ file, rows, warnings, omissions, error, data, references, resources }) => (
          <section key={file} className="grid gap-2 py-3">
            <h3 className="text-muted-foreground text-xs">{file}</h3>
            {error && <Notice title={error} />}
            {data?.handoff && (
              <HandoffReviewPanel
                handoff={data.handoff}
                collections={data.collections}
                merging={new Set(rows.filter((r) => r.changes).map((r) => r.id))}
                workspace={workspace}
              />
            )}
            {rows.map((row) => (
              <PreviewRow
                key={row.item.id}
                row={row}
                globals={data?.sourceKind === 'Globals'}
                file={file}
                folded={groups.length > 1}
                similar={
                  data?.handoff || !row.target
                    ? []
                    : matches
                        .filter(
                          (other) =>
                            other.matchKind === row.matchKind &&
                            other.action !== row.action &&
                            'requests' in other.item === 'requests' in row.item,
                        )
                        .map((other) => other.id)
                }
                handoff={!!data?.handoff}
                pick={pick}
                planning={planning}
                accepted={accepted}
                accept={accept}
              />
            ))}
            {!!references?.length && (
              <CappedList
                items={references}
                cap={6}
                noun="references"
                className="divide-y text-xs"
                render={(ref) => (
                  <li key={ref.position} className="flex flex-wrap justify-between gap-1 py-1">
                    <span>
                      {ref.position}. {ref.kind}
                    </span>
                    <span>{ref.file ? `File ${ref.file}` : ref.status}</span>
                  </li>
                )}
              />
            )}
            {!!resources?.length && (
              <FoldGroup name="Scripts, examples and authorization" count={resources.length} folded>
                <CappedList
                  items={resources}
                  cap={6}
                  noun="resources"
                  className="divide-y text-xs"
                  render={(resource) => (
                    <li
                      key={resource.position}
                      className="flex flex-wrap justify-between gap-1 py-1"
                    >
                      <span>
                        {resource.position}. {resource.kind} ({resource.scope})
                      </span>
                      <span>{resource.status}</span>
                    </li>
                  )}
                />
              </FoldGroup>
            )}
            {(warnings.length > 0 || omissions.length > 0) && (
              <Notice tone="warning" title={count(warnings.length, 'warning')}>
                {omissions.length > 0 && <p>Unsupported items include {omissions.join(', ')}.</p>}
                {warnings.map((warning) => (
                  <p key={warning}>{warning}</p>
                ))}
              </Notice>
            )}
          </section>
        ))}
      </div>
    </>
  );
}
