import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import { useRef } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { reviewSessionsOf } from '../reviewSessions';
import { agentWord } from './asking/agentWord';
import { usePrAsks } from './asking/usePrAsks';
import { ChangesBar } from './changes/ChangesBar';
import { ChangesPane } from './changes/ChangesPane';
import { FilesColumn } from './changes/FilesColumn';
import { FinishDialog } from './finish/FinishDialog';
import { PrNotices } from './PrNotices';
import { prNotes } from './prNotes';
import { type ReviewLanding, usePrReview } from './reading/usePrReview';
import { AboutPanel } from './side/AboutPanel';
import { CommentsPanel } from './side/CommentsPanel';
import { SideColumn } from './side/SideColumn';
import type { PrActs } from './usePrActs';
import { usePrWriting } from './writing/usePrWriting';

const FILES = { min: 180, max: 560, initial: 264, step: 32 };
const SIDE = { min: 240, max: 640, initial: 320, step: 32 };
/** Laid over the diff it is this wide at most, clear of the files. */
const SIDE_OVER = 420;
/** The diff keeps this many pixels between them. */
const DIFF_MIN = 360;

/** The pull request to read: its files, their diff with every thread, and the comments or details. */
export function PrReview(props: {
  pr: PrDetail;
  /** Where to land, once the changes are read. */
  at?: ReviewLanding;
  acts: PrActs;
  sessions: readonly TreeRow[];
  /** The project's agent; undefined until it is read. */
  agent: string | null | undefined;
  onDiscard: (draft: PrDraft) => void;
  /** Finish review is open. */
  finishing: boolean;
  onFinishing: (open: boolean) => void;
}) {
  const { pr, acts } = props;
  const row = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const look = useDiffLook();
  const review = usePrReview(pr, props.at, row, search);
  const { columns, stack, threads, tab } = review;
  const { room } = stack;
  const writing = usePrWriting(pr);
  const asks = usePrAsks(pr, props.agent, acts.read);
  const who = agentWord(props.agent);
  const rounds = reviewSessionsOf(props.sessions, pr).all;
  const notes = prNotes({
    pr,
    acts,
    threads,
    writing,
    asks,
    who,
    checkedBy: (round) =>
      agentWord(rounds.find(({ review }) => review?.round === round)?.agent ?? props.agent),
    shows: review.shows,
    since: review.view === 'since',
    whole: review.whole?.path,
    onDiscard: props.onDiscard,
  });
  return (
    <>
      <PrNotices
        pr={pr}
        since={review.since}
        onAnswers={review.answers}
        onDecide={review.decide}
        onFinish={() => props.onFinishing(true)}
      />
      {/* biome-ignore lint/a11y/noStaticElementInteractions: its keys walk the diff from any control inside. */}
      <div ref={row} onKeyDown={stack.onKeyDown} className="relative flex min-h-0 flex-1">
        {columns.files && (
          <KeptColumn
            side="left"
            name="mesa.pr.files.width"
            label="Resize files"
            bounds={FILES}
            keep={DIFF_MIN}
          >
            <FilesColumn
              // The provider counts every change, which the shorter diff is not.
              files={review.view === 'since' && review.diff.data ? [] : pr.files}
              stack={stack}
              search={search}
              notesOn={(path) => notes.on(path).filter(({ counts }) => counts).length}
              onHide={() => columns.showFiles(false)}
              current={review.current}
              onShow={review.showFile}
              // A deleted one is not at the head.
              onOpenFile={(file) => file.status !== 'D' && review.setWhole(file)}
            />
          </KeptColumn>
        )}
        <div
          ref={room}
          style={{ minWidth: DIFF_MIN }}
          className="flex min-h-0 flex-1 basis-0 flex-col"
        >
          <ChangesBar
            view={review.view}
            onView={review.showView}
            stack={stack}
            threads={threads}
            onStep={review.step}
            look={look}
            onFiles={columns.files ? undefined : () => columns.showFiles(true)}
            onSide={columns.side ? undefined : () => columns.showSide(true)}
          />
          {review.diff.data && notes.adrift.length > 0 && (
            <div className="max-h-1/2 shrink-0 overflow-y-auto border-b px-3">{notes.adrift}</div>
          )}
          <ChangesPane
            pr={pr}
            view={review.view}
            diff={review.diff}
            stack={stack}
            notes={notes}
            writing={writing}
            onAll={(path) => review.goToPlace({ path, line: null })}
            look={look.look}
            whole={review.whole}
            onWhole={review.setWhole}
          />
        </div>
        {columns.side && (
          <KeptColumn
            side="right"
            name="mesa.pr.side.width"
            label="Resize comments and details"
            bounds={columns.sideOver ? { ...SIDE, max: SIDE_OVER } : SIDE}
            keep={DIFF_MIN}
            over={columns.sideOver}
          >
            <SideColumn
              tab={tab}
              onTab={review.setTab}
              comments={
                pr.threads.length + pr.drafts.length + pr.heldBack.length + pr.conversation.length
              }
              onHide={() => columns.showSide(false)}
            >
              {tab === 'comments' ? (
                <CommentsPanel
                  pr={pr}
                  acts={acts}
                  who={who}
                  review={review}
                  notes={notes}
                  answers={asks.answers}
                  onDiscard={props.onDiscard}
                />
              ) : (
                <AboutPanel pr={pr} since={review.since} sessions={props.sessions} />
              )}
            </SideColumn>
          </KeptColumn>
        )}
      </div>
      {props.finishing && (
        <FinishDialog
          pr={pr}
          asks={asks}
          onFinish={acts.finish}
          onDecide={() => {
            props.onFinishing(false);
            review.decide?.();
          }}
          onClose={() => props.onFinishing(false)}
        />
      )}
    </>
  );
}
