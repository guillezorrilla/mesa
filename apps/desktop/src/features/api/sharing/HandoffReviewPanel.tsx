import type { ApiCollection, ApiImport, ApiWorkspace } from '@mesa/core/browser';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { FoldGroup } from '@/components/lists/FoldGroup';

function routeChange(
  request: ApiCollection['requests'][number],
  matches: ApiCollection['requests'] | undefined,
  incoming?: boolean,
) {
  if (!matches?.length) return incoming ? 'Added' : 'Local only, kept';
  if (matches.length > 1) return 'Ambiguous name';
  const [match] = matches;
  if (match?.method !== request.method) return 'Method changed';
  if (match.url.split(/[?#]/)[0] !== request.url.split(/[?#]/)[0])
    return 'URL differs or is masked';
  return 'Same route';
}

function Definitions({
  item,
  other,
  incoming,
}: {
  item: ApiCollection;
  other: ApiCollection[];
  incoming?: boolean;
}) {
  const byName = new Map<string, ApiCollection['requests']>();
  for (const request of other.flatMap((c) => c.requests)) {
    const key = request.name.trim();
    const group = byName.get(key);
    if (group) group.push(request);
    else byName.set(key, [request]);
  }
  return (
    <div className="min-w-0 space-y-1 bg-background p-3">
      <SectionLabel>{incoming ? 'Incoming' : 'Local draft'}</SectionLabel>
      {item.variables.length > 0 && <p>Variables {item.variables.map((v) => v.key).join(', ')}</p>}
      {item.requests.length === 0 && <p>No requests</p>}
      {item.requests.map((r) => {
        const matches = byName.get(r.name.trim());
        return (
          <div key={r.id}>
            <span className="mr-2 font-mono">{r.method}</span>
            {r.name}
            <p className="text-muted-foreground">{routeChange(r, matches, incoming)}</p>
            {incoming && r.auth === 'blocked' && (
              <p className="text-muted-foreground">Choose authorization before sending.</p>
            )}
            {incoming && r.body && <p>Body {r.body}</p>}
            {incoming && <p className="font-mono text-muted-foreground">{r.url}</p>}
            {r.headers.length > 0 && (
              <p className="text-muted-foreground">
                Headers{' '}
                {r.headers
                  .map((h) => (incoming && h.value ? `${h.key} ${h.value}` : h.key))
                  .join(', ')}
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}

export function HandoffReviewPanel({
  handoff,
  collections,
  workspace,
}: {
  handoff: NonNullable<ApiImport['handoff']>;
  collections: ApiCollection[];
  workspace: ApiWorkspace;
}) {
  return (
    <div className="grid gap-2 rounded-md border bg-panel p-3 text-xs">
      <p className="font-medium">
        {handoff.workspace} from {handoff.author}, revision {handoff.revision}
      </p>
      <p className="text-muted-foreground">
        The author label is unverified. Restored copies use new IDs, disabled headers and empty
        variables. Requests are compared by name. Local drafts stay intact.
      </p>
      {collections.map((item) => {
        const local = workspace.collections.filter((c) => c.name.trim() === item.name.trim());
        return (
          <FoldGroup key={item.id} name={`Compare ${item.name}`} folded={collections.length > 1}>
            <div className="grid gap-px rounded-md border bg-border sm:grid-cols-2">
              {local.length ? (
                local.map((c) => <Definitions key={c.id} item={c} other={[item]} />)
              ) : (
                <p className="bg-background p-3">No local collection with this name</p>
              )}
              <Definitions item={item} other={local} incoming />
            </div>
          </FoldGroup>
        );
      })}
    </div>
  );
}
