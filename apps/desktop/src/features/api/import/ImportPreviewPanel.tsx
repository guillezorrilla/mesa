import type { ApiWorkspace } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Notice } from '@/components/status/Notice';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { HandoffReviewPanel } from '../sharing/HandoffReviewPanel';
import type { ImportState } from './useImport';

type Summary = NonNullable<ImportState['summary']>;
type Row = Summary['groups'][number]['rows'][number];

const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;

function PreviewRow({
  row,
  file,
  folded,
  toggle,
}: {
  row: Row;
  file: string;
  folded: boolean;
  toggle: (id: string) => void;
}) {
  const { item, base, name, conflict, skip } = row;
  return (
    <div>
      <div className="flex flex-wrap items-center gap-2">
        <div className="mr-auto min-w-0">
          <strong>{base}</strong>
          <p className="text-muted-foreground text-xs">
            {'requests' in item ? 'Collection' : 'Environment'},{' '}
            {count(item.variables.length, 'variable')}
          </p>
          {conflict && (
            <p className="text-xs">Name in use. {skip ? 'Skipped' : `Copy as ${name}`}</p>
          )}
        </div>
        {row.selectable && (
          <SegmentedControl
            label={`${conflict ? 'Conflict' : 'Import'} for ${base} in ${file}`}
            options={[
              ['copy', 'Copy'],
              ['skip', 'Skip'],
            ]}
            value={skip ? 'skip' : 'copy'}
            onChange={() => toggle(item.id)}
          />
        )}
      </div>
      {'requests' in item && (
        <FoldGroup name={count(item.requests.length, 'request')} folded={folded}>
          <ul className="max-h-52 overflow-auto">
            {item.requests.map((r) => (
              <li key={r.id} className="py-1">
                <span className="mr-2 font-mono text-xs">{r.method}</span>
                {r.name}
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
  conflicts,
  failed,
  allowPartial,
  setAllowPartial,
  toggle,
  all,
  setAll,
  fileCount,
  workspace,
}: Summary & { workspace: ApiWorkspace }) {
  const requests = draft.collections.reduce((sum, c) => sum + c.requests.length, 0);
  return (
    <>
      <div aria-live="polite" className="tabular-nums">
        <p className="font-medium">
          {count(draft.collections.length, 'collection')}, {count(requests, 'request')},{' '}
          {count(draft.environments.length, 'environment')}
        </p>
        <p className="text-muted-foreground text-xs">
          {fileCount ? count(fileCount, 'file') : 'Pasted definition'},{' '}
          {count(draft.warnings.length, 'warning')}, {failed} failed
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
      {conflicts.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-auto">{count(conflicts.length, 'name conflict')}</span>
          <SegmentedControl
            label="Apply to all conflicts"
            options={[
              ['copy', 'Copy all'],
              ['skip', 'Skip all'],
            ]}
            value={all}
            onChange={setAll}
          />
        </div>
      )}
      <div className="divide-y">
        {groups.map(({ file, rows, warnings, error, data }) => (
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
            {warnings.length > 0 && (
              <Notice tone="warning" title={count(warnings.length, 'warning')}>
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
                toggle={toggle}
              />
            ))}
          </section>
        ))}
      </div>
    </>
  );
}
