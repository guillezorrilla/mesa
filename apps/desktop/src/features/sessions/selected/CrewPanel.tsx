import type { TreeRow } from '@mesa/core';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { CrewChoices } from './CrewChoices';
import { CrewHeader } from './CrewHeader';
import { CrewSetups } from './CrewSetups';
import { CrewTaskCard } from './CrewTaskCard';
import type { CrewCard } from './crewPlan';
import { useCrew } from './useCrew';
import { useCrewCardActions } from './useCrewCardActions';
import { useRefreshOnStamp } from './useRefreshOnStamp';

/** What the Crew panel does to a child: the Sessions screen's own send, stop and select. */
export type CrewActions = {
  send: (id: string, prompt: string, form: HTMLFormElement) => void;
  stop: (id: string) => void;
  select: (id: string) => void;
  /** A session's Setup sessions on the Board (CONTEXT.md, Worktree). */
  setupsOf: (id: string) => readonly TreeRow[];
};

/**
 * A parent's crew beside its terminal (CONTEXT.md, Crew), at a glance: a header counting its
 * cards by state over a bar with one segment per task (per worker with no tasks; CrewHeader); what
 * waits on the person first (CrewChoices: open decision gates on its tasks, open questions from
 * its workers); then one card per task in plan order with its worker folded in, and one per
 * worker with no task (crewCards, CrewTaskCard, its buttons in useCrewCardActions); then its
 * branches and setup, folded (CrewSetups). A new `stamp` (a child's state changed on the Board)
 * reads it all again.
 */
export function CrewPanel(props: {
  sessionId: string;
  /** Its project, where a task's worker starts; none for a General session. */
  project?: string;
  stamp: string;
  actions: CrewActions;
  onClose: () => void;
}) {
  const read = useCrew(props.sessionId);
  const { crew, tasks, open, questions, cards, refresh, answered } = read;
  const act = useCrewCardActions(read, { sessionId: props.sessionId, project: props.project });
  /** The card whose composer is open, and whether it writes a follow-up or a message. */
  const [composing, setComposing] = useState<{ key: string; follow: boolean }>();
  /** Why the last gate option did not resolve its gate (resolved elsewhere first). */
  const [gateRefused, setGateRefused] = useState<string>();
  useRefreshOnStamp(props.stamp, refresh);
  const rows = crew.data;
  /** Opens a card's composer, a Message or a Follow up, or closes it when it is the open one. */
  const toggleComposer = (card: CrewCard, follow: boolean) =>
    setComposing(
      composing?.key === card.key && composing.follow === follow
        ? undefined
        : { key: card.key, follow },
    );
  const now = Date.now();
  return (
    <aside
      aria-label="Crew"
      className="flex h-full w-96 min-h-0 shrink-0 flex-col border-l bg-card"
    >
      <CrewHeader
        cards={cards}
        // One segment per task, or per worker when there are no tasks.
        bar={tasks.length ? cards.filter((card) => card.task) : cards}
        refreshing={crew.busy}
        onRefresh={() => void refresh()}
        onClose={props.onClose}
      />
      <div className="grid min-h-0 flex-1 content-start gap-3 overflow-auto pb-3">
        <CrewChoices
          gates={open}
          questions={questions}
          cards={cards}
          onGateDone={async (refused) => {
            setGateRefused(refused);
            await refresh();
          }}
          onAnswered={answered}
        />
        {gateRefused && (
          <p role="alert" className="mx-3 text-xs text-state-failed">
            {gateRefused}
          </p>
        )}
        {!rows ? (
          <Muted className="px-3 py-2">{crew.error ? 'Could not read the crew' : 'Reading'}</Muted>
        ) : !cards.length ? (
          <Muted className="px-3 py-2">No workers yet. Start one with New worker.</Muted>
        ) : (
          <section aria-label="Plan" data-testid="session-crew" className="grid gap-1.5">
            <SectionLabel className="px-3 pt-2">Plan</SectionLabel>
            {cards.map((card) => (
              <CrewTaskCard
                key={card.key}
                card={card}
                now={now}
                composing={
                  composing?.key === card.key
                    ? composing.follow
                      ? 'follow'
                      : 'message'
                    : undefined
                }
                onCompose={(follow) => toggleComposer(card, follow)}
                next={{
                  onFollow: () => toggleComposer(card, true),
                  onRetry: (reuse) => void act.retry(card, reuse),
                  onKeepAwake: () => void act.keepAwake(card),
                }}
                onSend={(text, form) =>
                  composing?.follow
                    ? void act.followUp(card, text, () => {
                        form.reset();
                        setComposing(undefined);
                      })
                    : card.worker && props.actions.send(card.worker.id, text, form)
                }
                onOpen={props.actions.select}
                onStop={() => card.worker && props.actions.stop(card.worker.id)}
                merging={act.busy === card.key}
                outcome={act.outcomes[card.key]}
                onMerge={() => void act.merge(card)}
                onStart={props.project ? () => void act.start(card) : undefined}
                starting={act.busy === card.key}
              />
            ))}
          </section>
        )}
        <CrewSetups
          workers={(rows ?? []).filter((row) => cards.some((card) => card.worker?.id === row.id))}
          setupsOf={props.actions.setupsOf}
          onOpen={props.actions.select}
        />
      </div>
    </aside>
  );
}
