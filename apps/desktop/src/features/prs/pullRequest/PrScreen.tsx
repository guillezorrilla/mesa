import type { PrDraft, TreeRow } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import { AutoMergeLine } from './AutoMergeLine';
import { FinishDialog } from './finish/FinishDialog';
import { PrActions } from './PrActions';
import { PrHead } from './PrHead';
import { PrReview } from './PrReview';
import { usePrActs } from './usePrActs';

/**
 * One pull request, opened from the Reviews list: what it is and what to do with it, then its files,
 * their diff with every comment on its line, and the comments or details beside. Read when it opens.
 */
export function PrScreen(
  props: PrRef & {
    /** Where to land (WorkspaceView); its changes when not said. */
    at?: 'answers' | 'finish';
    /** Back to the Reviews list. */
    onBack: () => void;
    /** The board's sessions: a live review session of this PR turns Start into Open review. */
    sessions?: readonly TreeRow[];
    /** The project's agent; undefined until it is read. */
    agent?: string | null;
  },
) {
  const { sessions = [] } = props;
  const show = useCommand('prs.show', { project: props.project, number: props.number });
  const acts = usePrActs(props, show.refresh);
  // The draft a Discard click asks about: it is deleted on the provider, with no undo.
  const [discarding, setDiscarding] = useState<PrDraft>();
  const [finishing, setFinishing] = useState(props.at === 'finish');
  const finish = () => setFinishing(true);
  const pr = show.data;
  if (!pr)
    return (
      <CenteredState
        alert={Boolean(show.error)}
        message={show.error?.message ?? 'Reading the pull request...'}
        action={
          <div className="flex gap-2">
            {show.error && (
              <Button size="sm" variant="outline" onClick={() => void show.refresh()}>
                Try again
              </Button>
            )}
            <Button size="sm" variant="ghost" data-testid="back-to-reviews" onClick={props.onBack}>
              Back to Reviews
            </Button>
          </div>
        }
      />
    );
  return (
    <div data-testid="pr-screen" className="flex h-full min-h-0 flex-col">
      <PrHead pr={pr} onBack={props.onBack}>
        <PrActions pr={pr} acts={acts} sessions={sessions} agent={props.agent} onFinish={finish} />
      </PrHead>
      {pr.state === 'open' && pr.autoMerge && (
        <AutoMergeLine method={pr.autoMerge} onCancel={acts.cancelAutoMerge} />
      )}
      <PrReview
        pr={pr}
        at={props.at === 'answers' ? props.at : undefined}
        acts={acts}
        sessions={sessions}
        onDiscard={setDiscarding}
        onFinish={finish}
      />
      {finishing && (
        <FinishDialog pr={pr} onFinish={acts.finish} onClose={() => setFinishing(false)} />
      )}
      {discarding && (
        <ActionDialog
          testId="discard-draft-dialog"
          title="Discard this draft?"
          description={`It is deleted on ${PR_CLIS[pr.provider].name} and cannot be restored.`}
          submit={{
            label: 'Discard draft',
            testId: 'confirm-discard-draft',
            disabled: false,
            variant: 'destructive',
          }}
          onSubmit={() => {
            setDiscarding(undefined);
            void acts.discard(discarding.id);
          }}
          onCancel={() => setDiscarding(undefined)}
        />
      )}
    </div>
  );
}
