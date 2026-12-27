import { useCommandWhen } from '@/lib/calls/useCommand';
import { FOCUSED_POLL_MS } from '@/lib/calls/useSessionEvents';
import { useAt } from '@/lib/time/useAt';
import { useEvery } from '@/lib/time/useEvery';
import { crewCards } from './crewPlan';

/**
 * A parent's crew as its Crew panel and its chat read it: its workers, its tasks, the open
 * decision gates on those tasks, the open questions its workers asked and their held reports,
 * folded into cards (crewCards); `refresh` reads them all again.
 */
export function useCrew(sessionId: string, enabled = true) {
  const crew = useCommandWhen(enabled, 'sessions.crew', { id: sessionId });
  const listed = useCommandWhen(enabled, 'tasks.list', { coordinator: sessionId });
  const gates = useCommandWhen(enabled, 'gates.list');
  const asked = useCommandWhen(enabled, 'reports.questions', { session: sessionId });
  const refresh = async () => {
    await Promise.all([crew.refresh(), listed.refresh(), gates.refresh(), asked.refresh()]);
  };
  const tasks = listed.data?.tasks ?? [];
  // Review results and checkout changes do not change the worker's state.
  useEvery(
    listed.refresh,
    tasks.some((task) => task.criteria?.length || task.deps.length) ? FOCUSED_POLL_MS : undefined,
  );
  const mine = new Set(tasks.map((task) => task.id));
  const open = (gates.data?.gates ?? []).filter((gate) => mine.has(gate.task));
  const questions = (asked.data?.questions ?? []).filter((question) => !question.answer);
  const held = (asked.data?.reports ?? []).filter(
    (report) => report.kind === 'done' && report.heldUntil,
  );
  useAt(held.flatMap((report) => report.heldUntil ?? []).sort()[0], asked.refresh);
  const cards = crewCards(
    tasks,
    crew.data ?? [],
    new Set(open.map((gate) => gate.task)),
    new Set(questions.map((question) => question.child)),
    new Set(held.map((report) => report.child)),
  );
  /** Drops an answered question at once, before the next read says so. */
  const answered = (id: string) =>
    asked.mutate((list) => ({
      ...list,
      questions: list.questions.filter((question) => question.id !== id),
    }));
  return { crew, listed, asked, tasks, open, questions, cards, refresh, answered };
}
