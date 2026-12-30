import type { ApiCollection, ApiImport, ApiWorkspace } from '@mesa/core/browser';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { FoldGroup } from '@/components/lists/FoldGroup';

function Definitions({ item, incoming }: { item: ApiCollection; incoming?: boolean }) {
  return (
    <div className="min-w-0 space-y-1 bg-background p-3">
      <SectionLabel>{incoming ? 'Incoming' : 'Local draft'}</SectionLabel>
      {item.variables.length > 0 && <p>Variables {item.variables.map((v) => v.key).join(', ')}</p>}
      {item.requests.length === 0 && <p>No requests</p>}
      {item.requests.map((r) => (
        <div key={r.id}>
          <span className="mr-2 font-mono">{r.method}</span>
          {r.name}
          {incoming && <p className="font-mono text-muted-foreground">{r.url}</p>}
          {r.headers.length > 0 && (
            <p className="text-muted-foreground">
              Headers {r.headers.map((h) => h.key).join(', ')}
            </p>
          )}
        </div>
      ))}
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
        variables. Local drafts stay intact.
      </p>
      {collections.map((item) => {
        const local = workspace.collections.filter((c) => c.name.trim() === item.name.trim());
        return (
          <FoldGroup key={item.id} name={`Compare ${item.name}`} folded={collections.length > 1}>
            <div className="grid gap-px rounded-md border bg-border sm:grid-cols-2">
              {local.length ? (
                local.map((c) => <Definitions key={c.id} item={c} />)
              ) : (
                <p className="bg-background p-3">No local collection with this name</p>
              )}
              <Definitions item={item} incoming />
            </div>
          </FoldGroup>
        );
      })}
    </div>
  );
}
