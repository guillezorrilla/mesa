import type { PrDetail, PrDraft } from '@mesa/core';
import { AnswerCard } from './asking/AnswerCard';
import type { Answer, PrAsks } from './asking/usePrAsks';
import { type Finding, myDrafts, threadOf, undecided, writerOf } from './drafts';
import { FindingCard } from './findings/FindingCard';
import { ThreadCard } from './threads/ThreadCard';
import type { Thread } from './threads/threadPlace';
import type { PrThreads } from './threads/usePrThreads';
import type { PrActs } from './usePrActs';
import { DraftNote } from './writing/DraftNote';
import { ReplyField } from './writing/ReplyField';
import { type PrWriting, replyId } from './writing/usePrWriting';

export type CardsOf = {
  pr: PrDetail;
  acts: PrActs;
  threads: PrThreads;
  writing: PrWriting;
  asks: PrAsks;
  /** The project's agent, for a finding that does not say who it is from. */
  who: string;
  /** The agent of the review session that ran a round. */
  checkedBy: (round: number) => string;
  onDiscard: (draft: PrDraft) => void;
};

/** What is said on the pull request, each drawn as a card; `placed`: it says its own place. */
export function prCards(props: CardsOf) {
  const { pr, acts, threads, writing, asks, onDiscard } = props;
  const on = { pr, acts, writing };
  const findings = undecided(pr);
  const draftCard = (draft: PrDraft, placed: boolean) => (
    <DraftNote key={draft.id} {...on} draft={draft} placed={placed} onDiscard={onDiscard} />
  );
  const findingCard = (finding: Finding, placed: boolean) => (
    <FindingCard
      key={finding.id}
      {...on}
      finding={finding}
      who={writerOf(finding, props.who)}
      selected={threads.selected === finding.id}
      placed={placed}
      onDiscard={onDiscard}
    />
  );
  const answerCard = (answer: Answer, placed: boolean) => {
    const { path, side, line, from = line } = answer.place;
    return (
      <AnswerCard
        key={answer.id}
        answer={answer}
        placed={placed}
        onUse={() => {
          // A field of its own, so it takes the place of nothing being written there.
          // Of the head it was asked at, so that after a push the field asks about its lines.
          writing.comment(
            path,
            { side, from, to: line },
            { id: `answer:${answer.id}`, head: answer.head, initial: answer.answer },
          );
          asks.close(answer.id);
        }}
        onClose={() => asks.close(answer.id)}
      />
    );
  };
  const threadCard = (thread: Thread, placed: boolean) => {
    const found = findings.filter((finding) => threadOf(pr, finding) === thread);
    const answers = myDrafts(pr).filter((draft) => threadOf(pr, draft) === thread);
    const mine = found.length > 0 || answers.length > 0 || writing.isOpen(replyId(thread.id));
    return (
      <ThreadCard
        key={thread.id}
        pr={pr}
        thread={thread}
        open={threads.isOpen(thread, mine)}
        selected={thread.id === threads.selected}
        placed={placed}
        checkedBy={props.checkedBy}
        onOpen={(open) => threads.setOpen(thread.id, open)}
        onResolve={
          // Only GitHub's threads can be resolved from here.
          pr.provider === 'github'
            ? async (resolved) => {
                if (await acts.resolve(thread.id, resolved)) threads.settle(thread.id);
              }
            : undefined
        }
        unsent={[
          ...found.map((finding) => (
            <FindingCard
              key={finding.id}
              {...on}
              finding={finding}
              who={writerOf(finding, props.who)}
              inThread
              onDiscard={onDiscard}
            />
          )),
          ...answers.map((draft) => (
            <DraftNote key={draft.id} {...on} draft={draft} inThread onDiscard={onDiscard} />
          )),
        ]}
      >
        <ReplyField {...on} thread={thread} />
      </ThreadCard>
    );
  };
  return { threadCard, findingCard, draftCard, answerCard };
}
