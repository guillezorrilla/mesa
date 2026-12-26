import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { useCommand } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { CompanyBadge } from '../company/CompanyBadge';
import { plainPath } from '../company/companyPath';
import { useVaultRefresh } from '../useVaultLook';
import { KIND_ICONS } from './VaultTree';

/**
 * `mesa vault search` for `text` under the screen's project and type filters: each item with its
 * numbered snippets, newest first after those whose path names every word, and how many were left
 * out unless `all`. One selects its item.
 */
export function VaultSearchResults(props: {
  looks: number;
  text: string;
  project?: string;
  type?: string;
  all: boolean;
  selected?: string;
  onSelect: (path: string) => void;
}) {
  const found = useCommand('vault.search', {
    text: props.text,
    project: props.project,
    type: props.type,
    all: props.all,
  });
  useVaultRefresh(props.looks, found.busy, found.refresh);
  const data = found.data;
  const what = `"${props.text}"${props.project || props.type ? ' under these filters' : ''}`;
  const said = !data
    ? undefined
    : data.total === 0
      ? `No items match ${what}.`
      : `${data.total} ${data.total === 1 ? 'item matches' : 'items match'} ${what}.` +
        (data.truncated ? ` Showing the first ${data.items.length}.` : '');
  const left = data?.leftOut
    ? ` ${data.leftOut} left out: history, replaced decisions and weak matches.`
    : '';
  return (
    <section aria-label="Vault search results" data-testid="vault-results" className="min-w-0 py-1">
      {!data && (
        <div className="grid min-h-48">
          {found.error ? (
            <RetryState
              title="The vault could not be searched"
              message={found.error.message}
              onRetry={found.refresh}
            />
          ) : (
            <WorkingState>Searching the vault</WorkingState>
          )}
        </div>
      )}
      {said && (
        <Muted data-testid="vault-results-said" size="xs" className="px-3 py-2">
          {said}
          {left}
        </Muted>
      )}
      {data?.problem && (
        <p role="status" className="px-3 py-2 text-state-waiting text-xs">
          {data.problem}
        </p>
      )}
      {data?.items.map((hit) => {
        const Icon = KIND_ICONS[hit.kind];
        return (
          <button
            key={hit.path}
            type="button"
            data-testid="vault-result"
            aria-pressed={props.selected === hit.path}
            title={hit.path}
            className={cn(
              'block w-full min-w-0 px-3 py-2 text-left text-sm hover:bg-accent/50 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring',
              props.selected === hit.path && 'bg-picked hover:bg-picked',
            )}
            onClick={() => props.onSelect(hit.path)}
          >
            <span className="flex min-w-0 items-center gap-2 font-medium">
              <Icon aria-hidden className="size-3.5 shrink-0" />
              <span className="truncate">{hit.title}</span>
              {hit.company !== undefined && <CompanyBadge name={hit.company} />}
            </span>
            <span className="block truncate text-[11px] text-muted-foreground">
              {hit.company === undefined ? hit.path : plainPath(hit.path)}
            </span>
            {hit.matches.map((match) => (
              <span
                key={match.line}
                data-testid="vault-snippet"
                className="mt-0.5 flex gap-2 font-mono text-[11px] leading-4"
              >
                <span className="shrink-0 text-muted-foreground">{match.line}</span>
                <span className="min-w-0 break-words">{match.text}</span>
              </span>
            ))}
          </button>
        );
      })}
    </section>
  );
}
