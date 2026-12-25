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
import { ThreadCard } from './threads/ThreadCard';
import type { Thread } from './threads/threadPlace';
import type { PrActs } from './usePrActs';
import { usePrReview } from './usePrReview';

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
}) {
  const { pr, acts } = props;
  const row = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const look = useDiffLook();
  const review = usePrReview(pr, props.at, row, search);
  const { columns, stack, threads, tab } = review;
  const { room } = stack;
  const card = (thread: Thread, placed: boolean) => (
    <ThreadCard
      key={thread.id}
      thread={thread}
      open={threads.isOpen(thread)}
      selected={thread.id === threads.selected}
      placed={placed}
      onOpen={(open) => threads.setOpen(thread.id, open)}
      onResolve={
        // Only GitHub's threads can be resolved from here.
        pr.provider === 'github'
          ? async (resolved) => {
              if (await acts.resolve(thread.id, resolved)) threads.settle(thread.id);
            }
          : undefined
      }
    />
  );
  return (
    <>
      <PrNotices pr={pr} since={review.since} onAnswers={review.answers} />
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
              notesOn={(path) => threads.shown.filter((thread) => thread.path === path).length}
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
          <ChangesPane
            pr={pr}
            view={review.view}
            diff={review.diff}
            stack={stack}
            threads={threads}
            look={look.look}
            renderThread={card}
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
              {tab === 'comments' ? (
                <CommentsPanel
                  pr={pr}
                  threads={threads}
                  inDiff={review.inDiff}
                  onGo={review.goToThread}
                  onGoToDraft={review.goToPlace}
                  canGoTo={review.canGoTo}
                  onDiscard={props.onDiscard}
                  renderThread={(thread) => card(thread, false)}
                />
              ) : (
                <AboutPanel pr={pr} since={review.since} sessions={props.sessions} />
              )}
            </SideColumn>
          </KeptColumn>
        )}
      </div>
    </>
  );
}
