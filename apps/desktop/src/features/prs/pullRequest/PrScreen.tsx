import type { TreeRow } from '@mesa/core';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import type { PrLanding } from '@/lib/window/workspaceView';
import { useLiveFindings } from './findings/useLiveFindings';
import { PrPage } from './PrPage';
import { usePrActs } from './usePrActs';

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
    <PrPage
      pr={pr}
      acts={acts}
      at={props.at}
      onBack={props.onBack}
      sessions={sessions}
      agent={props.agent}
    />
  );
}
