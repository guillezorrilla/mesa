import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { methodColor } from '../editor/methodColor';
import { ImportDiff } from './ImportDiff';
import { count } from './review';
import type { ImportState } from './useImport';

export type Summary = NonNullable<ImportState['summaries']>[number];
type Group = Summary['groups'][number];
export type Row = Group['rows'][number];

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid gap-1">
      <h4 className="font-medium text-xs">{title}</h4>
      {children}
    </section>
  );
}

function Requests({ row }: { row: Row }) {
  if (!('requests' in row.item)) return null;
  return (
    <Part title={`Requests in ${row.item.name.trim() || 'Untitled'}`}>
      <ul className="max-h-52 overflow-auto">
        {row.item.requests.map((r, i) => (
          <li key={r.id} className="grid grid-cols-[4rem_minmax(0,1fr)] items-baseline py-0.5">
            <span className={`font-mono text-[11px] ${methodColor(r.method)}`}>{r.method}</span>
            <span>
              {r.name}
              {row.outcomes?.[i]?.status === 'Skipped' && ' (skip)'}
              {r.auth === 'blocked' && ' (relink authorization)'}
              {row.outcomes?.[i]?.script && (
                <span className="block text-muted-foreground text-xs">
                  {row.outcomes[i].script}
                </span>
              )}
            </span>
          </li>
        ))}
      </ul>
    </Part>
  );
}

/** All a file holds and what it loses, folded while there is a choice to make above it. */
export function ImportDetails({
  group,
  matches,
  pick,
  planning,
}: Pick<Summary, 'pick' | 'planning'> & {
  group: Group;
  /** Every row of this destination that matches a local item. */
  matches: Row[];
}) {
  const { rows, warnings, omissions, data, references, resources } = group;
  const lost = warnings.length > 0 || omissions.length > 0;
  const requests = rows.some((row) => 'requests' in row.item);
  const compared = data?.handoff ? [] : rows.filter((row) => row.target);
  if (!lost && !requests && !compared.length && !references?.length && !resources?.length)
    return null;
  return (
    <FoldGroup
      name="Details"
      folded={rows.length > 0}
      action={
        lost && (
          <span className="flex items-center gap-1.5 text-muted-foreground text-xs">
            <TriangleAlert aria-hidden className="size-3.5 text-state-waiting" />
            {warnings.length ? count(warnings.length, 'warning') : 'Some items left out'}
          </span>
        )
      }
    >
      <div className="grid gap-4 pt-1 pb-2">
        {lost && (
          <Part title="Check before sending">
            <ul className="grid list-disc gap-1 pl-4 text-muted-foreground text-xs">
              {omissions.length > 0 && <li>Unsupported items include {omissions.join(', ')}.</li>}
              {warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </Part>
        )}
        {compared.map((row) => {
          const { item, target, action, matchKind } = row;
          const similar = matches.filter(
            (other) =>
              other.matchKind === matchKind &&
              other.action !== action &&
              'requests' in other.item === 'requests' in item,
          );
          return (
            target && (
              <Part key={item.id} title={`Compared with ${target.name}`}>
                <ImportDiff item={item} target={target} requestIds={row.requestIds} />
                {similar.length > 0 && (
                  <Button
                    type="button"
                    className="h-auto max-w-full justify-self-start whitespace-normal text-left"
                    size="sm"
                    variant="outline"
                    disabled={planning}
                    onClick={() =>
                      pick(
                        similar.map((other) => other.id),
                        action,
                      )
                    }
                  >
                    Apply {action} to {similar.length} other{' '}
                    {matchKind === 'postmanId' ? 'ID' : 'name'}{' '}
                    {similar.length === 1 ? 'match' : 'matches'}
                  </Button>
                )}
              </Part>
            )
          );
        })}
        {rows.map((row) => (
          <Requests key={row.item.id} row={row} />
        ))}
        {!!references?.length && (
          <Part title="Listed in this export">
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
          </Part>
        )}
        {!!resources?.length && (
          <Part title="Scripts, examples and authorization">
            <CappedList
              items={resources}
              cap={6}
              noun="resources"
              className="divide-y text-xs"
              render={(resource) => (
                <li key={resource.position} className="flex flex-wrap justify-between gap-1 py-1">
                  <span>
                    {resource.position}. {resource.kind} ({resource.scope})
                  </span>
                  <span>{resource.status}</span>
                </li>
              )}
            />
          </Part>
        )}
      </div>
    </FoldGroup>
  );
}
