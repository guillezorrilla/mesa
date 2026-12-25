import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import { useRef } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { ChangesBar } from './changes/ChangesBar';
import { ChangesPane } from './changes/ChangesPane';
import { FilesColumn } from './changes/FilesColumn';
import { PrNotices } from './PrNotices';
import { AboutPanel } from './side/AboutPanel';
import { CommentsPanel } from './side/CommentsPanel';
import { SideColumn } from './side/SideColumn';
import type { PrActs } from './usePrActs';
import { usePrNotes } from './usePrNotes';
import { usePrReview } from './usePrReview';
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
  at?: 'answers';
  acts: PrActs;
  sessions: readonly TreeRow[];
  onDiscard: (draft: PrDraft) => void;
  /** Opens Finish review. */
  onFinish: () => void;
}) {
  const { pr, acts } = props;
  const row = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const look = useDiffLook();
  const review = usePrReview(pr, props.at, row, search);
  const { columns, stack, threads, tab } = review;
  const { room } = stack;
  const writing = usePrWriting(pr);
  const notes = usePrNotes({ pr, acts, threads, writing, onDiscard: props.onDiscard });
  // What is being written on a file the changes no longer have.
  const adrift = review.diff.data
    ? writing.comments.filter((comment) => !review.inDiff(comment.path))
    : [];
  return (
    <>
      <PrNotices pr={pr} onAnswers={review.answers} onFinish={props.onFinish} />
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
              files={pr.files}
              stack={stack}
              search={search}
              notesOn={(path) => notes.on(path, false).filter(({ counts }) => counts).length}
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
            stack={stack}
            threads={threads}
            onStep={review.step}
            look={look}
            onFiles={columns.files ? undefined : () => columns.showFiles(true)}
            onSide={columns.side ? undefined : () => columns.showSide(true)}
          />
          <ChangesPane
            pr={pr}
            diff={review.diff}
            stack={stack}
            notes={notes}
            writing={writing}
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
              comments={pr.threads.length + pr.drafts.length + pr.conversation.length}
              onHide={() => columns.showSide(false)}
            >
              {adrift.length > 0 && (
                <div className="px-3">
                  {adrift.map((comment) => notes.commentField(comment, { placed: true }))}
                </div>
              )}
              {tab === 'comments' ? (
                <CommentsPanel
                  pr={pr}
                  threads={threads}
                  notes={notes}
                  inDiff={review.inDiff}
                  onGo={review.goToThread}
                  onGoToDraft={review.goToPlace}
                  onDiscard={props.onDiscard}
                />
              ) : (
                <AboutPanel pr={pr} sessions={props.sessions} />
              )}
            </SideColumn>
          </KeptColumn>
        )}
      </div>
    </>
  );
}
