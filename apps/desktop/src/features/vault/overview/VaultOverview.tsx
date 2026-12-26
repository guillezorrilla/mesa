import { ArrowRight, Library } from 'lucide-react';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { HubCard } from './HubCard';
import { RecentGoalsCard } from './RecentGoalsCard';
import { RelatedNotesCard } from './RelatedNotesCard';

/**
 * A project's vault overview (`mesa vault context`): its hub, read with its links, beside its
 * related notes and recent sessions, each opening in the Vault screen. A project with none of
 * them yet gets a place to begin.
 */
export function VaultOverview(props: {
  project: string;
  onItem: (path: string) => void;
  onImport?: () => void;
}) {
  const { data, error, refresh } = useCommand('vault.context', { project: props.project });
  if (error)
    return (
      <RetryAlert
        title="The project's knowledge could not be read"
        message={error.message}
        onRetry={refresh}
      />
    );
  if (!data)
    return (
      <div className="grid min-h-64">
        <WorkingState>Reading project knowledge</WorkingState>
      </div>
    );
  const { hub, notes, goals } = data;
  const side = notes.length > 0 || goals.length > 0;
  return (
    <section data-testid="vault-overview" aria-label="Vault overview" className="space-y-5">
      <div className="flex items-center gap-3">
        <span className="flex size-10 items-center justify-center rounded-xl border bg-card text-muted-foreground">
          <Library aria-hidden className="size-5" />
        </span>
        <div>
          <h3 className="text-base font-medium">Project knowledge</h3>
          <Muted size="xs">Notes, decisions, and session summaries in your vault.</Muted>
        </div>
      </div>
      {!hub && !side ? (
        <div className="grid min-h-64 rounded-lg border">
          <CenteredState
            icon={Library}
            title="A home for your project knowledge"
            message="Bring in context from your sources, or save a note, decision, or summary from a session. It will appear here."
            action={
              props.onImport && (
                <Button size="sm" variant="outline" onClick={props.onImport}>
                  Import context <ArrowRight aria-hidden />
                </Button>
              )
            }
          />
        </div>
      ) : (
        <div
          className={`grid items-start gap-4 ${hub && side ? 'lg:grid-cols-[minmax(0,1fr)_minmax(18rem,22rem)]' : ''}`}
        >
          {hub && <HubCard hub={hub} onItem={props.onItem} />}
          {side && (
            <div className="min-w-0 space-y-4">
              {notes.length > 0 && <RelatedNotesCard notes={notes} onItem={props.onItem} />}
              {goals.length > 0 && <RecentGoalsCard goals={goals} onItem={props.onItem} />}
            </div>
          )}
        </div>
      )}
    </section>
  );
}
