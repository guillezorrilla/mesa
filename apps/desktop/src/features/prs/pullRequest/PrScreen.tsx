import type { PrDraft, TreeRow } from '@mesa/core';
import { useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import type { PrLanding } from '@/lib/window/workspaceView';
import { AutoMergeLine } from '../merge/AutoMergeLine';
import { useLiveFindings } from './findings/useLiveFindings';
import { PrActions } from './PrActions';
import { PrHead } from './PrHead';
import { PrReview } from './PrReview';
import { usePrActs } from './usePrActs';
import { DiscardDialog } from './writing/DiscardDialog';

/**
 * One pull request, opened from the Reviews list: what it is and what to do with it, then its files,
 * their diff with every comment on its line, and the comments or details beside. Read when it opens.
 */
export function PrScreen(
  props: PrRef & {
    /** Where to land (WorkspaceView); its changes when not said. */
    at?: PrLanding;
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
  useLiveFindings(props, sessions, show.refresh);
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
        <PrActions
          pr={pr}
          acts={acts}
          sessions={sessions}
          agent={props.agent}
          onFinish={() => setFinishing(true)}
        />
      </PrHead>
      {pr.state === 'open' && pr.autoMerge && (
        <AutoMergeLine method={pr.autoMerge} onCancel={acts.cancelAutoMerge} />
      )}
      <PrReview
        pr={pr}
        at={props.at === 'finish' ? undefined : props.at}
        acts={acts}
        sessions={sessions}
        agent={props.agent}
        onDiscard={setDiscarding}
        finishing={finishing}
        onFinishing={setFinishing}
      />
      {discarding && (
        <DiscardDialog
          pr={pr}
          draft={discarding}
          onDiscard={() => {
            setDiscarding(undefined);
            void acts.discard(discarding.id);
          }}
          onCancel={() => setDiscarding(undefined)}
        />
      )}
    </div>
  );
}
