import type { TreeRow } from '@mesa/core';
import { RefreshCw, Users, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { useCall } from '@/lib/useCommand';
import { cn } from '@/lib/utils';
import { stateTone } from '../stateTone';
import { CrewChoices } from './CrewChoices';
import { CrewSetups } from './CrewSetups';
import { type CardOutcome, CrewTaskCard } from './CrewTaskCard';
import { type CrewCard, crewSummary, PHASE_STATE } from './crewPlan';
import { StopWorkerDialog } from './StopWorkerDialog';
import { useCrew } from './useCrew';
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
 * cards by state over a bar with one segment per task (per worker with no tasks); what waits on the person first (CrewChoices:
 * open decision gates on its tasks, open questions from its workers); then one card per task in
 * plan order with its worker folded in, and one per worker with no task (crewCards,
 * CrewTaskCard); then its branches and setup, folded (CrewSetups). A new `stamp` (a child's state
 * changed on the Board) reads it all again.
 */
export function CrewPanel(props: {
  sessionId: string;
  /** Its project, where a task's worker starts; none for a General session. */
  project?: string;
  stamp: string;
  actions: CrewActions;
  onClose: () => void;
}) {
  const { crew, listed, tasks, open, questions, cards, refresh, answered } = useCrew(
    props.sessionId,
  );
  const call = useCall();
  /** The card whose composer is open, and whether it writes a follow-up or a message. */
  const [composing, setComposing] = useState<{ key: string; follow: boolean }>();
  const [stopping, setStopping] = useState<CrewCard>();
  const [busy, setBusy] = useState<string>();
  /** Each card's last Start or Merge outcome, by its key. */
  const [outcomes, setOutcomes] = useState<Record<string, CardOutcome>>({});
  /** Why the last gate option did not resolve its gate (resolved elsewhere first). */
  const [gateRefused, setGateRefused] = useState<string>();
  useRefreshOnStamp(props.stamp, refresh);
  const said = (key: string, outcome?: CardOutcome) =>
    setOutcomes(({ [key]: _gone, ...rest }) => (outcome ? { ...rest, [key]: outcome } : rest));
  const rows = crew.data;
  // One segment per task, or per worker when there are no tasks.
  const bar = tasks.length ? cards.filter((card) => card.task) : cards;
  const merge = async (card: CrewCard) => {
    if (!card.worker) return;
    setBusy(card.key);
    const done = await call('sessions.merge', { id: card.worker.id });
    setBusy(undefined);
    said(
      card.key,
      !done.ok
        ? { text: done.error.message, failed: true }
        : done.data.merged
          ? { text: `Merged ${done.data.branch} into this session`, failed: false, merged: true }
          : {
              text: `Not merged: ${done.data.conflicts.join(', ')} conflict; the merge was aborted`,
              failed: true,
            },
    );
    await crew.refresh();
  };
  const start = async (card: CrewCard) => {
    if (!props.project || !card.task) return;
    setBusy(card.key);
    const started = await call('tasks.start', {
      id: card.task.id,
      project: props.project,
      parent: props.sessionId,
    });
    setBusy(undefined);
    said(card.key, started.ok ? undefined : { text: started.error.message, failed: true });
    await Promise.all([listed.refresh(), crew.refresh()]);
  };
  // A settled card's next step: a follow-up to its worker, or its task retried.
  const followUp = async (card: CrewCard, text: string, form: HTMLFormElement) => {
    if (!card.worker) return;
    setBusy(card.key);
    const done = await call('tasks.follow', { worker: card.worker.id, text });
    setBusy(undefined);
    said(
      card.key,
      done.ok
        ? { text: `Follow-up ${done.data.task}: ${done.data.delivery}`, failed: false }
        : { text: done.error.message, failed: true },
    );
    if (done.ok) {
      form.reset();
      setComposing(undefined);
    }
    await Promise.all([listed.refresh(), crew.refresh()]);
  };
  const retry = async (card: CrewCard, reuse: boolean) => {
    if (!props.project || !card.task) return;
    setBusy(card.key);
    const back = await call('tasks.retry', { id: card.task.id });
    const started = back.ok
      ? await call('tasks.start', {
          id: card.task.id,
          project: props.project,
          parent: props.sessionId,
          reuse,
        })
      : back;
    setBusy(undefined);
    said(card.key, started.ok ? undefined : { text: started.error.message, failed: true });
    await Promise.all([listed.refresh(), crew.refresh()]);
  };
  const keepAwake = async (card: CrewCard) => {
    if (!card.worker) return;
    const kept = await call('tasks.keepAwake', { worker: card.worker.id });
    said(
      card.key,
      kept.ok ? { text: 'Kept awake', failed: false } : { text: kept.error.message, failed: true },
    );
    await crew.refresh();
  };
  const now = Date.now();
  return (
    <aside
      aria-label="Crew"
      className="flex h-full w-96 min-h-0 shrink-0 flex-col border-l bg-card"
    >
      <header className="grid shrink-0 gap-2 border-b px-3 py-2">
        <div className="flex min-w-0 items-center gap-2">
          <Users aria-hidden className="size-4 shrink-0 text-state-working" />
          <span className="text-sm font-medium">Crew</span>
          <span data-testid="crew-summary" className="truncate text-xs text-muted-foreground">
            {crewSummary(cards)}
          </span>
          <span className="ml-auto" />
          <IconButton
            label="Refresh crew"
            icon={RefreshCw}
            disabled={crew.busy}
            className={cn(crew.busy && '[&_svg]:animate-spin')}
            onClick={() => void refresh()}
          />
          <IconButton label="Close crew" icon={X} onClick={props.onClose} />
        </div>
        {bar.length > 0 && (
          <div
            aria-hidden
            data-testid="crew-bar"
            className="grid gap-1"
            style={{ gridTemplateColumns: `repeat(${bar.length}, minmax(0, 1fr))` }}
          >
            {bar.map((card) => (
              <span
                key={card.key}
                data-phase={card.phase}
                className={cn('h-1.5 rounded-full', stateTone(PHASE_STATE[card.phase]).fill)}
              />
            ))}
          </div>
        )}
      </header>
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
                onCompose={(follow) =>
                  setComposing(
                    composing?.key === card.key && composing.follow === follow
                      ? undefined
                      : { key: card.key, follow },
                  )
                }
                next={{
                  onFollow: () =>
                    setComposing(
                      composing?.key === card.key && composing.follow
                        ? undefined
                        : { key: card.key, follow: true },
                    ),
                  onRetry: (reuse) => void retry(card, reuse),
                  onKeepAwake: () => void keepAwake(card),
                }}
                onSend={(text, form) =>
                  composing?.follow
                    ? void followUp(card, text, form)
                    : card.worker && props.actions.send(card.worker.id, text, form)
                }
                onOpen={props.actions.select}
                onStop={() => setStopping(card)}
                merging={busy === card.key}
                outcome={outcomes[card.key]}
                onMerge={() => void merge(card)}
                onStart={props.project ? () => void start(card) : undefined}
                starting={busy === card.key}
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
      {stopping?.worker && (
        <StopWorkerDialog
          title={stopping.title}
          onStop={() => {
            if (stopping.worker) props.actions.stop(stopping.worker.id);
            setStopping(undefined);
          }}
          onCancel={() => setStopping(undefined)}
        />
      )}
    </aside>
  );
}
