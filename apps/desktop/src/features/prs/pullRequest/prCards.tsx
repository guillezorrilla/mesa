import type { PrDetail, PrDraft } from '@mesa/core';
import { AnswerCard } from './asking/AnswerCard';
import { FollowUpField } from './asking/FollowUpField';
import type { Answer, PrAsks } from './asking/usePrAsks';
import { type Finding, myDrafts, threadOf, undecided, writerOf } from './drafts';
import { FindingCard } from './findings/FindingCard';
import { ThreadCard } from './threads/ThreadCard';
import type { Thread } from './threads/threadPlace';
import type { PrThreads } from './threads/usePrThreads';
import type { PrActs } from './usePrActs';
import { DraftNote } from './writing/DraftNote';
import { ReplyField } from './writing/ReplyField';
import { followId, type PrWriting, replyId } from './writing/usePrWriting';

export type CardsOf = {
  pr: PrDetail;
  acts: PrActs;
  threads: PrThreads;
  writing: PrWriting;
  asks: PrAsks;
  /** The project's agent, for a finding that does not say who it is from. */
  who: string;
  onDiscard: (draft: PrDraft) => void;
};

/** What is said on the pull request, each drawn as a card; `placed`: it says its own place. */
export function prCards(props: CardsOf) {
  const { pr, acts, threads, writing, asks, onDiscard } = props;
  const on = { pr, acts, writing };
  const findings = undecided(pr);
  const draftCard = (draft: PrDraft, placed: boolean) => (
    <DraftNote
      key={draft.id}
      {...on}
      draft={draft}
      selected={threads.selected === draft.id}
      placed={placed}
      onDiscard={onDiscard}
    />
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
    const follow = followId(answer.id);
    const following = writing.isOpen(follow) && !answer.place.outdated;
    const close = () => {
      asks.close(answer.id);
      writing.close(follow);
    };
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
          close();
        }}
        onFollowUp={following || answer.place.outdated ? undefined : () => writing.open(follow)}
        followUp={following && <FollowUpField {...{ pr, asks, writing, answer }} />}
        onClose={close}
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
        onOpen={(open) => threads.setOpen(thread.id, open)}
        onResolve={async (resolved) => {
          if (await acts.resolve(thread.id, resolved)) threads.settle(thread.id);
        }}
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
