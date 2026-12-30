import type { ApiImportAction, ApiWorkspace } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Notice } from '@/components/status/Notice';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { HandoffReviewPanel } from '../sharing/HandoffReviewPanel';
import { count } from './review';
import type { ImportState } from './useImport';

type BulkAction = ApiImportAction | 'mixed';
type Summary = NonNullable<ImportState['summary']>;
type Row = Summary['groups'][number]['rows'][number];

const bulkLabel = 'Apply to all';
const actions = [
  ['copy', 'Copy'],
  ['skip', 'Skip'],
  ['merge', 'Merge'],
  ['replace', 'Replace'],
] as const;

function PreviewRow({
  row,
  file,
  folded,
  handoff,
  pick,
  planning,
}: Pick<Summary, 'pick' | 'planning'> & {
  row: Row;
  file: string;
  folded: boolean;
  handoff: boolean;
}) {
  const { item, name, matchKind, target, action } = row;
  const additions = row.additions && new Set(row.additions.requests);
  return (
    <div className="grid gap-1">
      <div className="flex flex-wrap items-center gap-2">
        <div className="mr-auto min-w-0">
          <strong>{item.name.trim() || 'Untitled'}</strong>
          <p className="text-muted-foreground text-xs">
            {'requests' in item ? 'Collection' : 'Environment'},{' '}
            {count(item.variables.length, 'variable')}
          </p>
        </div>
        <SegmentedControl<ApiImportAction>
          label={`Import ${item.name} from ${file}`}
          options={target && !handoff ? actions : actions.slice(0, 2)}
          value={action}
          disabled={planning}
          onChange={(choice) => pick(item.id, choice)}
        />
      </div>
      {target && (
        <p className="text-xs">
          {matchKind === 'postmanId' ? 'Same Postman ID' : 'Same name only'} as {target.name} (
          {count(target.variables.length, 'variable')}
          {'requests' in target && `, ${count(target.requests.length, 'request')}`}).
        </p>
      )}
      {matchKind === 'backend' && (
        <p className="text-xs">
          A backend draft uses this name. Copy or skip to keep its checkout link intact.
        </p>
      )}
      {matchKind === 'ambiguous' && (
        <p className="text-xs">Multiple matches. Replacement unavailable.</p>
      )}
      {row.additions && (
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
            {item.requests.map((r) => (
              <li key={r.id} className="py-1">
                <span className="mr-2 font-mono text-xs">{r.method}</span>
                {r.name}
                {additions && (additions.has(r.id) ? ' (add)' : ' (skip)')}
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
  failed,
  replaced,
  allowPartial,
  setAllowPartial,
  pick,
  planning,
  setAll,
  fileCount,
  workspace,
}: Summary & { workspace: ApiWorkspace }) {
  const rows = groups.flatMap((g) => g.rows);
  const first = rows[0]?.action;
  return (
    <>
      <div aria-live="polite" className="rounded-md bg-panel p-3 tabular-nums">
        <p className="font-medium">{report.counts}</p>
        <p className="text-muted-foreground text-xs">
          {fileCount ? count(fileCount, 'file') : 'Pasted definition'},{' '}
          {count(draft.warnings.length, 'warning')}
        </p>
      </div>
      {failed > 0 && failed < groups.length && (
        <Label>
          <Checkbox
            checked={allowPartial}
            onCheckedChange={(checked) => setAllowPartial(checked === true)}
          />
          Skip {count(failed, 'file')} that could not be imported
        </Label>
      )}
      {rows.length > 1 && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-auto">{bulkLabel}</span>
          <SegmentedControl<BulkAction>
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
      <div className="divide-y bg-background">
        {groups.map(({ file, rows, warnings, omissions, error, data }) => (
          <section key={file} className="grid gap-2 py-3">
            <h3 className="text-muted-foreground text-xs">{file}</h3>
            {error && <Notice title={error} />}
            {data?.handoff && (
              <HandoffReviewPanel
                handoff={data.handoff}
                collections={data.collections}
                workspace={workspace}
              />
            )}
            {(warnings.length > 0 || omissions.length > 0) && (
              <Notice tone="warning" title={count(warnings.length, 'warning')}>
                {omissions.length > 0 && <p>Unsupported items include {omissions.join(', ')}.</p>}
                {warnings.map((warning) => (
                  <p key={warning}>{warning}</p>
                ))}
              </Notice>
            )}
            {rows.map((row) => (
              <PreviewRow
                key={row.item.id}
                row={row}
                file={file}
                folded={groups.length > 1}
                handoff={!!data?.handoff}
                pick={pick}
                planning={planning}
              />
            ))}
          </section>
        ))}
      </div>
    </>
  );
}
