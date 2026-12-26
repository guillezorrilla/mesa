import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import { useRef, useState } from 'react';
import type { PrLanding } from '@/lib/window/workspaceView';
import { AutoMergeLine } from '../merge/AutoMergeLine';
import { PrActions } from './PrActions';
import { PrHead } from './PrHead';
import { PrReview } from './PrReview';
import { usePrReview } from './reading/usePrReview';
import type { PrActs } from './usePrActs';
import { DiscardDialog } from './writing/DiscardDialog';

/** A pull request that was read: its head with what to do with it, over its changes and comments. */
export function PrPage(props: {
  pr: PrDetail;
  acts: PrActs;
  /** All its changes, read beside it. */
  changes: Parameters<typeof usePrReview>[4];
  at?: PrLanding;
  onBack: () => void;
  sessions: readonly TreeRow[];
  agent: string | null | undefined;
}) {
  const { pr, acts, at, sessions, agent } = props;
  const row = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const review = usePrReview(
    pr,
    at === 'finish' ? undefined : at,
    row,
    search,
    props.changes,
    acts.kept,
  );
  // The draft a Discard click asks about: it is deleted on the provider, with no undo.
  const [discarding, setDiscarding] = useState<PrDraft>();
  const [finishing, setFinishing] = useState(at === 'finish');
  return (
    <div data-testid="pr-screen" className="flex h-full min-h-0 flex-col">
      <PrHead pr={pr} onBack={props.onBack} onChecks={review.showChecks}>
        <PrActions
          pr={pr}
          acts={acts}
          sessions={sessions}
          agent={agent}
          onFinish={() => setFinishing(true)}
        />
      </PrHead>
      {pr.state === 'open' && pr.autoMerge && (
        <AutoMergeLine method={pr.autoMerge} onCancel={acts.cancelAutoMerge} />
      )}
      <PrReview
        pr={pr}
        review={review}
        row={row}
        search={search}
        acts={acts}
        sessions={sessions}
        agent={agent}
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
