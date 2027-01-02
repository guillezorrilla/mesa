import type { ApiImportAction } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Notice } from '@/components/status/Notice';
import { HandoffChanges } from '../sharing/HandoffChanges';
import { HandoffReviewPanel } from '../sharing/HandoffReviewPanel';
import { ImportDetails, type Row, type Summary } from './ImportDetails';
import { count } from './review';

type BulkAction = ApiImportAction | 'mixed';

const bulkLabel = 'Apply to all';
const actions = [
  ['copy', 'Copy'],
  ['skip', 'Skip'],
  ['merge', 'Merge'],
  ['replace', 'Replace'],
] as const;
const handoffActions = actions.slice(0, 3);
const newActions = [
  ['copy', 'Add'],
  ['skip', 'Skip'],
] as const;

/** What the chosen action does, in one line; nothing for a new item that keeps its name. */
function effect({ item, name, matchKind, target, action, additions }: Row, handoff: boolean) {
  const reason =
    matchKind === 'backend'
      ? 'A backend draft uses this name and stays linked. '
      : matchKind === 'ambiguous'
        ? 'Matches more than one item here. '
        : '';
  if (action === 'skip') return `${reason}Not imported.`;
  if (action === 'replace')
    return `Overwrites ${target?.name ?? name}, including your local edits. You can undo the import until you edit it.`;
  if (action === 'merge')
    return additions && !handoff
      ? `Adds ${count(additions.requests.length, 'request')} and ${count(additions.variables.length, 'variable')} to ${name}. Everything already there stays unchanged.`
      : `Changes only what you accept in ${name}.`;
  const copy = name === item.name ? 'Adds a separate copy.' : `Adds a copy as ${name}.`;
  if (target)
    return `${matchKind === 'postmanId' ? (target.name === item.name ? 'Already here.' : `Already here as ${target.name}.`) : `Same name as ${target.name}, which may be unrelated.`} ${copy}`;
  return reason || name !== item.name ? `${reason}${copy}` : '';
}

function PreviewRow({
  row,
  globals,
  file,
  alone,
  handoff,
  pick,
  planning,
  accepted,
  accept,
}: Pick<Summary, 'pick' | 'planning' | 'accepted' | 'accept'> & {
  row: Row;
  globals: boolean;
  file: string;
  /** The import's only item: skipping it is what Cancel does. */
  alone: boolean;
  handoff: boolean;
}) {
  const { item, name, target, action } = row;
  const variables = count(item.variables.length, 'variable');
  const note = effect(row, handoff);
  return (
    <div className="grid gap-1.5">
      <div className="flex flex-wrap items-center gap-2">
        <div className="mr-auto min-w-0">
          <strong>{item.name.trim() || 'Untitled'}</strong>
          <p className="text-muted-foreground text-xs tabular-nums">
            {'requests' in item
              ? `${count(item.requests.length, 'request')}, ${variables}`
              : `${globals ? 'Globals' : 'Environment'}, ${variables}`}
          </p>
        </div>
        {(target || !alone) && (
          <SegmentedControl<ApiImportAction>
            className="max-w-full flex-wrap"
            label={`Import ${item.name} from ${file}`}
            options={(target ? (handoff ? handoffActions : actions) : newActions).filter(
              ([value]) => !alone || value !== 'skip',
            )}
            value={action}
            disabled={planning}
            onChange={(choice) => pick([item.id], choice)}
          />
        )}
      </div>
      <p aria-live="polite" className="text-muted-foreground text-xs empty:hidden">
        {note}
      </p>
      {row.changes && (
        <HandoffChanges
          name={name}
          changes={row.changes}
          accepted={accepted[item.id] ?? []}
          accept={(ids) => accept(item.id, ids)}
        />
      )}
    </div>
  );
}

export function ImportPreviewPanel({
  groups,
  pick,
  planning,
  setAll,
  workspace,
  accepted,
  accept,
  alone,
  named,
}: Summary & {
  alone: boolean;
  /** The import has several files, in this workspace or another, so each says which it is. */
  named: boolean;
}) {
  const rows = groups.flatMap((g) => g.rows);
  const first = rows[0]?.action;
  const matches = groups.flatMap((g) => (g.data?.handoff ? [] : g.rows.filter((r) => r.target)));
  return (
    <>
      {rows.length > 1 && (
        <div className="flex flex-wrap items-center gap-2">
          <p className="mr-auto">
            {bulkLabel}{' '}
            <span aria-live="polite" className="text-muted-foreground text-xs tabular-nums">
              {rows.filter((row) => row.outcome !== 'skip').length} of {rows.length} selected
            </span>
          </p>
          <SegmentedControl<BulkAction>
            className="max-w-full flex-wrap"
            label={bulkLabel}
            options={
              !rows.some((row) => row.target)
                ? newActions
                : groups.some((g) => g.data?.handoff)
                  ? actions.slice(0, 2)
                  : actions
            }
            value={rows.every((r) => r.action === first) ? first : 'mixed'}
            disabled={planning}
            onChange={(action) => {
              if (action !== 'mixed') setAll(action);
            }}
          />
        </div>
      )}
      <div className="divide-y">
        {groups.map((group) => {
          const { file, rows: items, error, data } = group;
          return (
            <section key={file} className="grid gap-2 py-3 first:pt-0 last:pb-0">
              {(named || error || data?.handoff) && (
                <h3 className="text-muted-foreground text-xs">{file}</h3>
              )}
              {error && <Notice title={error} />}
              {data?.handoff && (
                <HandoffReviewPanel
                  handoff={data.handoff}
                  collections={data.collections}
                  workspace={workspace}
                />
              )}
              {items.map((row) => (
                <PreviewRow
                  key={row.item.id}
                  row={row}
                  globals={data?.sourceKind === 'Globals'}
                  file={file}
                  alone={alone}
                  handoff={!!data?.handoff}
                  pick={pick}
                  planning={planning}
                  accepted={accepted}
                  accept={accept}
                />
              ))}
              <ImportDetails group={group} matches={matches} pick={pick} planning={planning} />
            </section>
          );
        })}
      </div>
    </>
  );
}
