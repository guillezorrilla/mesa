import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import {
  canPost,
  counted,
  PR_CLIS,
  PROMPT_ONLY,
  promptGuarded,
  reviewing,
  reviewLabel,
} from '@mesa/core/browser';
import { ExternalLink as ExternalIcon } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Stat } from '@/components/figures/Stat';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { StartProgress } from '@/components/steps/StartProgress';
import { Muted } from '@/components/text/Muted';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import { cn } from '@/lib/utils';
import { useNavigate } from '@/lib/window/useNavigate';
import { reviewSessionsOf } from '../reviewSessions';
import { AutoMergeLine } from './AutoMergeLine';
import { MergeButton } from './MergeButton';
import { PrDetailPanel } from './PrDetailPanel';
import { PrStatusPanel } from './PrStatusPanel';
import { ReviewStartButton } from './ReviewStartButton';
import { useStartReview } from './useStartReview';
import { useUsualReview } from './useUsualReview';

// The states a review session can be started from; done and drafts-waiting have their own step.
const ROUND: Partial<Record<PrDetail['bucket'], 'first' | 'next'>> = {
  need: 'first',
  updated: 'next',
  waiting: 'next',
};

const CHECK_LABEL = {
  passing: { label: 'Checks pass', dot: 'bg-state-idle' },
  failing: { label: 'Checks failing', dot: 'bg-state-failed' },
  pending: { label: 'Checks running', dot: 'bg-state-waiting' },
} as const;

/**
 * One pull request, opened from a Reviews list: where it stands for me in one sentence with the
 * next step, then my comments, my Pending drafts and its files. Read when it opens.
 */
export function PrScreen(
  props: PrRef & {
    /** The detail tab last picked on this PR, kept by the app. */
    tab?: string;
    onTab?: (tab: string) => void;
    /** The board's sessions: a live review session of this PR turns Start into Open review. */
    sessions?: readonly TreeRow[];
    /** The project's agent: only Claude review sessions may post (#803's guard). */
    agent?: string | null;
  },
) {
  const show = useCommand('prs.show', { project: props.project, number: props.number });
  const run = useRun();
  const navigate = useNavigate();
  const pr = show.data;
  const review = useStartReview({ project: props.project, number: props.number });
  const { usual, save } = useUsualReview(props.project);
  // The draft a Discard click asks about: it is deleted on the provider, with no undo.
  const [discarding, setDiscarding] = useState<PrDraft>();
  if (!pr) return <Muted>{show.error ? show.error.message : 'Reading the pull request...'}</Muted>;
  // A draft never changes the Reviews list, so only this PR is read again.
  const discard = async (draft: PrDraft) => {
    setDiscarding(undefined);
    if (await run('prs.discard', { project: pr.project, number: pr.number, id: draft.id }))
      await show.refresh();
  };
  const resolve = async (thread: string, resolved: boolean) => {
    const ref = { project: pr.project, number: pr.number, thread };
    if (await run('prs.resolve', resolved ? ref : { ...ref, reopen: true })) await show.refresh();
  };
  const checks = pr.checks ? CHECK_LABEL[pr.checks] : undefined;
  const open = (id: string) => navigate?.({ kind: 'session', id });
  const reviews = reviewSessionsOf(props.sessions ?? [], pr);
  const round = ROUND[pr.bucket];
  // An idle round the author has news since is not opened as is: Re-review asks prs start, which
  // opens it again on the same head or starts the next round on the new one.
  const opened =
    reviews.live && (reviewing(reviews.live) || pr.bucket !== 'updated') ? reviews.live : undefined;
  // One step: `mesa prs start` reads the PR, checks out its head and opens the session at once.
  const step =
    pr.bucket === 'need'
      ? 'Read the PR and check out its head'
      : 'Read the PR and your last comments, and check out its new head';
  const action = round && !review.steps && (
    <ReviewStartButton
      round={round}
      live={opened?.id}
      usual={usual}
      host={PR_CLIS[pr.provider].name}
      noPost={
        canPost(props.agent)
          ? undefined
          : props.agent === undefined
            ? 'Loading project'
            : `Posting needs Claude; ${pr.project} reviews with ${props.agent ?? 'no agent'}.`
      }
      onStart={async (mode, always) => {
        if (always) await save(mode);
        await review.start(mode, step);
      }}
      onOpen={open}
    />
  );
  // Merging goes through gh, so only an open GitHub PR offers it; the merged PR is read again.
  // While GitHub auto-merge is on, the PR offers Cancel auto-merge instead.
  const merge =
    pr.state === 'open' &&
    pr.provider === 'github' &&
    (pr.autoMerge ? (
      <AutoMergeLine
        method={pr.autoMerge}
        onCancel={async () => {
          const ref = { project: pr.project, number: pr.number, auto: 'off' as const };
          if (await run('prs.merge', ref)) await show.refresh();
        }}
      />
    ) : (
      <MergeButton
        pr={pr}
        onMerge={async (method, yes, auto) => {
          const ref = {
            project: pr.project,
            number: pr.number,
            method,
            ...(auto ? { auto: 'on' as const } : {}),
          };
          if (await run('prs.merge', yes ? { ...ref, yes } : ref)) await show.refresh();
        }}
      />
    ));
  const last = reviews.all.at(-1);
  return (
    <div data-testid="pr-screen" className="space-y-5">
      <div className="flex min-w-0 items-center gap-2 text-muted-foreground text-xs">
        <span className="shrink-0">{pr.project}</span>
        <span>·</span>
        <span className="min-w-0 truncate font-mono">
          {pr.branch} {'->'} {pr.base}
        </span>
        <ExternalLink
          className="ml-auto inline-flex shrink-0 items-center gap-1 whitespace-nowrap hover:text-foreground"
          href={pr.url}
        >
          Open on {PR_CLIS[pr.provider].name}
          <ExternalIcon aria-hidden className="size-3" />
        </ExternalLink>
      </div>
      <div className="space-y-1.5">
        <h2 className="text-balance break-words font-semibold text-xl tracking-tight">
          {pr.title} <span className="font-normal text-muted-foreground">#{pr.number}</span>
        </h2>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted-foreground text-sm">
          <span className="text-foreground">{pr.author}</span>
          <span className="tabular-nums">
            <Stat added={pr.additions} removed={pr.deletions} className="font-sans text-sm" /> ·{' '}
            {counted(pr.files.length, 'file')}
          </span>
          {checks && (
            <span className="inline-flex items-center gap-1.5">
              <span className={cn('size-1.5 rounded-full', checks.dot)} />
              {checks.label}
            </span>
          )}
        </div>
      </div>
      {last && (
        <p data-testid="review-label" className="text-muted-foreground text-xs">
          {last.review && reviewLabel(last.review)}
          {reviewing(last) ? ' · running' : ''}
          {promptGuarded(last.agent, last.review) && ` · ${PROMPT_ONLY}`}
        </p>
      )}
      <PrStatusPanel
        pr={pr}
        action={
          (action || merge) && (
            <>
              {action}
              {merge}
            </>
          )
        }
      />
      {review.note && <Muted>{review.note}</Muted>}
      {review.steps && (
        <StartProgress
          title={`Starting the review of #${pr.number}`}
          steps={review.steps}
          session={review.session}
          onBack={review.reset}
          onSession={open}
        />
      )}
      <PrDetailPanel
        pr={pr}
        onDiscard={setDiscarding}
        onResolve={pr.provider === 'github' ? resolve : undefined}
        tab={props.tab}
        onTab={props.onTab}
      />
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
          onSubmit={() => discard(discarding)}
          onCancel={() => setDiscarding(undefined)}
        />
      )}
    </div>
  );
}
