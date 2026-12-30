import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import type { RefObject } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { agentWord } from '@/features/models/agentWord';
import { checksOf } from '../checks/failingChecks';
import { usePrAsks } from './asking/usePrAsks';
import { ChangesBar } from './changes/ChangesBar';
import { ChangesMenu } from './changes/ChangesMenu';
import { ChangesPane } from './changes/ChangesPane';
import { FilesColumn } from './changes/FilesColumn';
import { FinishDialog } from './finish/FinishDialog';
import { PrNoticeLine } from './notice/PrNoticeLine';
import { prNotes } from './prNotes';
import type { PrReviewState } from './reading/usePrReview';
import { AboutPanel } from './side/AboutPanel';
import { ChecksPanel } from './side/ChecksPanel';
import { CommentsPanel } from './side/CommentsPanel';
import { SideColumn } from './side/SideColumn';
import type { PrActs } from './usePrActs';
import { usePrWriting } from './writing/usePrWriting';

const FILES = { min: 180, max: 560, initial: 264, step: 32 };
const SIDE = { min: 296, max: 640, initial: 320, step: 32 };
/** Laid over the diff it is this wide at most, clear of the files. */
const SIDE_OVER = 420;
/** The diff keeps this many pixels between them. */
const DIFF_MIN = 360;

/** The pull request to read: its files, their diff with every thread, and the comments or details. */
export function PrReview(props: {
  pr: PrDetail;
  /** Where the reader is in it. */
  review: PrReviewState;
  /** What its columns share. */
  row: RefObject<HTMLDivElement | null>;
  /** The search over its files. */
  search: RefObject<HTMLInputElement | null>;
  acts: PrActs;
  sessions: readonly TreeRow[];
  /** The project's agent; undefined until it is read. */
  agent: string | null | undefined;
  onDiscard: (draft: PrDraft) => void;
  /** Finish review is open. */
  finishing: boolean;
  onFinishing: (open: boolean) => void;
}) {
  const { pr, acts, review, row, search } = props;
  const look = useDiffLook();
  const { columns, stack, threads, tab } = review;
  const { room } = stack;
  const writing = usePrWriting(pr);
  const asks = usePrAsks(pr, props.agent, acts.read);
  const who = agentWord(props.agent);
  const notes = prNotes({
    pr,
    acts,
    threads,
    writing,
    asks,
    who,
    shows: review.shows,
    since: review.view === 'since',
    whole: review.whole?.path,
    onDiscard: props.onDiscard,
  });
  return (
    <>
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
              fresh={review.view === 'all' ? review.fresh : undefined}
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
            which={
              review.showView && (
                <ChangesMenu
                  pr={pr}
                  view={review.view}
                  onView={review.showView}
                  fresh={review.fresh?.size}
                  since={review.since}
                  failed={review.freshFailed}
                />
              )
            }
            stack={stack}
            threads={threads}
            onStep={review.step}
            look={look}
            onFiles={columns.files ? undefined : () => columns.showFiles(true)}
            onSide={columns.side ? undefined : () => columns.showSide(true)}
          />
          <PrNoticeLine pr={pr} review={review} />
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
            label="Resize what is beside the changes"
            bounds={columns.sideOver ? { ...SIDE, max: SIDE_OVER } : SIDE}
            keep={DIFF_MIN}
            over={columns.sideOver}
          >
            <SideColumn
              tab={tab}
              onTab={review.setTab}
              checks={checksOf(pr)}
              comments={
                pr.threads.length + pr.drafts.length + pr.heldBack.length + pr.conversation.length
              }
              onHide={() => columns.showSide(false)}
            >
              {tab === 'comments' && (
                <CommentsPanel
                  pr={pr}
                  acts={acts}
                  who={who}
                  review={review}
                  notes={notes}
                  answers={asks.answers}
                  onDiscard={props.onDiscard}
                />
              )}
              {tab === 'checks' && (
                <ChecksPanel pr={pr} onChanged={() => void (acts.kept || acts.read())} />
              )}
              {tab === 'about' && (
                <AboutPanel pr={pr} since={review.since} sessions={props.sessions} />
              )}
            </SideColumn>
          </KeptColumn>
        )}
      </div>
      {props.finishing && !acts.kept && (
        <FinishDialog
          pr={pr}
          asks={asks}
          onFinish={acts.finish}
          onNew={() => {
            props.onFinishing(false);
            review.setWhole(undefined);
            review.showView?.('since');
          }}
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
