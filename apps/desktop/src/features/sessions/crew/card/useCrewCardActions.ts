import { useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { CardOutcome, CrewCard } from '../crewPlan';
import type { useCrew } from '../useCrew';

/**
 * What a Crew card's buttons do to its task or worker: Merge, Start, Follow up, Retry and Keep
 * awake, each through the CLI; the card it runs on (`busy`) and each card's last outcome, by key.
 */
export function useCrewCardActions(
  read: ReturnType<typeof useCrew>,
  /** The coordinator and its project, where a task's worker starts; none for a General session. */
  where: { sessionId: string; project?: string },
) {
  const { crew, listed } = read;
  const call = useCall();
  const [busy, setBusy] = useState<string>();
  const [outcomes, setOutcomes] = useState<Record<string, CardOutcome>>({});
  const said = (key: string, outcome?: CardOutcome) =>
    setOutcomes(({ [key]: _gone, ...rest }) => (outcome ? { ...rest, [key]: outcome } : rest));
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
    if (!where.project || !card.task) return;
    setBusy(card.key);
    const started = await call('tasks.start', {
      id: card.task.id,
      project: where.project,
      parent: where.sessionId,
    });
    setBusy(undefined);
    said(card.key, started.ok ? undefined : { text: started.error.message, failed: true });
    await Promise.all([listed.refresh(), crew.refresh()]);
  };
  /** A follow-up to a settled card's worker; `sent` runs once it is given, before the read. */
  const followUp = async (card: CrewCard, text: string, sent: () => void) => {
    if (!card.worker) return;
    setBusy(card.key);
    const done = await call('tasks.follow', { worker: card.worker.id, text });
    setBusy(undefined);
    said(
      card.key,
      done.ok
        ? {
            text:
              done.data.delivery === 'queued'
                ? 'Follow-up queued: this worker starts it after its turn'
                : 'Follow-up given to this worker',
            failed: false,
          }
        : { text: done.error.message, failed: true },
    );
    if (done.ok) sent();
    await Promise.all([listed.refresh(), crew.refresh()]);
  };
  const retry = async (card: CrewCard, reuse: boolean) => {
    if (!where.project || !card.task) return;
    setBusy(card.key);
    const back = await call('tasks.retry', { id: card.task.id });
    const started = back.ok
      ? await call('tasks.start', {
          id: card.task.id,
          project: where.project,
          parent: where.sessionId,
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
  return { busy, outcomes, merge, start, followUp, retry, keepAwake };
}
