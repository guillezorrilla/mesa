import type { PrDetail, PrDraft, TreeRow } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';
import { type DiffFile, diffFiles } from '@/features/git/diff/diffFiles';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import { useCommand } from '@/lib/calls/useCommand';
import { ChangesBar } from './changes/ChangesBar';
import { ChangesPane } from './changes/ChangesPane';
import { FilesColumn } from './changes/FilesColumn';
import { PrNotices } from './PrNotices';
import { AboutPanel } from './side/AboutPanel';
import { CommentsPanel } from './side/CommentsPanel';
import { SideColumn, type SideTab } from './side/SideColumn';
import { ThreadCard } from './threads/ThreadCard';
import type { Thread } from './threads/threadPlace';
import { usePrThreads } from './threads/usePrThreads';
import type { PrActs } from './usePrActs';
import { usePrColumns } from './usePrColumns';
import { useReviewKeys } from './useReviewKeys';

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
  const columns = usePrColumns(row);
  const [tab, setTab] = useState<SideTab>('comments');
  const [whole, setWhole] = useState<DiffFile>();
  const diff = useCommand('prs.diff', { project: pr.project, number: pr.number });
  const stack = useDiffStack(diffFiles(diff.data?.rows ?? []), `pr:${pr.project}:${pr.number}`);
  const look = useDiffLook();
  const threads = usePrThreads(pr, stack, () => {
    setTab('comments');
    columns.showSide(true);
  });
  const inDiff = (path: string | null) => stack.files.some((file) => file.path === path);
  /** Before going to a place in the diff: nothing stays over it. */
  const uncover = () => {
    setWhole(undefined);
    if (columns.sideOver) columns.showSide(false);
  };
  const step = (by: 1 | -1) => {
    uncover();
    threads.step(by);
  };
  const answers = () => {
    const [first] = threads.answers;
    if (!first) return;
    uncover();
    threads.go(first);
  };
  useReviewKeys({
    n: () => step(1),
    p: () => step(-1),
    t: () => {
      columns.showFiles(true);
      // Once the column is there.
      requestAnimationFrame(() => search.current?.focus());
    },
  });
  // The opener's place, once: where the changes stop being read, whether they came or not.
  const ready = Boolean(diff.data ?? diff.error);
  const land = useEffectEvent(() => props.at === 'answers' && answers());
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() => land());
    return () => cancelAnimationFrame(frame);
  }, [ready]);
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
              await acts.resolve(thread.id, resolved);
              threads.settle(thread.id);
            }
          : undefined
      }
    />
  );
  return (
    <>
      <PrNotices pr={pr} onAnswers={threads.answers.length ? answers : undefined} />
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
              notesOn={(path) => pr.threads.filter((thread) => thread.path === path).length}
              onHide={() => columns.showFiles(false)}
              current={whole ?? stack.current}
              onShow={(key) => {
                uncover();
                stack.show(key);
              }}
              onOpenFile={setWhole}
            />
          </KeptColumn>
        )}
        <div
          ref={stack.room}
          style={{ minWidth: DIFF_MIN }}
          className="flex min-h-0 flex-1 basis-0 flex-col"
        >
          <ChangesBar
            stack={stack}
            threads={threads}
            onStep={step}
            look={look}
            onFiles={columns.files ? undefined : () => columns.showFiles(true)}
            onSide={columns.side ? undefined : () => columns.showSide(true)}
          />
          <ChangesPane
            pr={pr}
            diff={diff}
            stack={stack}
            threads={threads}
            look={look.look}
            renderThread={card}
            whole={whole}
            onWhole={setWhole}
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
              onTab={setTab}
              comments={pr.threads.length + pr.drafts.length + pr.conversation.length}
              onHide={() => columns.showSide(false)}
            >
              {tab === 'comments' ? (
                <CommentsPanel
                  pr={pr}
                  threads={threads}
                  inDiff={inDiff}
                  onGo={(thread) => {
                    if (inDiff(thread.path)) uncover();
                    threads.go(thread);
                  }}
                  onGoToDraft={(draft) => {
                    uncover();
                    threads.goTo(draft);
                  }}
                  onDiscard={props.onDiscard}
                  renderThread={(thread) => card(thread, false)}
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
