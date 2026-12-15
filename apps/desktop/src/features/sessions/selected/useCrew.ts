import { useCommand } from '@/lib/useCommand';
import { crewCards } from './crewPlan';

/**
 * A parent's crew as its Crew panel and its chat read it: its workers, its tasks, the open
 * decision gates on those tasks and the open questions its workers asked, folded into cards
 * (crewCards); `refresh` reads them all again.
 */
export function useCrew(sessionId: string) {
  const crew = useCommand('sessions.crew', { id: sessionId });
  const listed = useCommand('tasks.list', { coordinator: sessionId });
  const gates = useCommand('gates.list');
  const asked = useCommand('reports.questions', { session: sessionId });
  const refresh = async () => {
    await Promise.all([crew.refresh(), listed.refresh(), gates.refresh(), asked.refresh()]);
  };
  const tasks = listed.data?.tasks ?? [];
  const mine = new Set(tasks.map((task) => task.id));
  const open = (gates.data?.gates ?? []).filter((gate) => mine.has(gate.task));
  const questions = (asked.data?.questions ?? []).filter((question) => !question.answer);
  const cards = crewCards(
    tasks,
    crew.data ?? [],
    new Set(open.map((gate) => gate.task)),
    new Set(questions.map((question) => question.child)),
  );
  /** Drops an answered question at once, before the next read says so. */
  const answered = (id: string) =>
    asked.mutate((list) => ({
      ...list,
      questions: list.questions.filter((question) => question.id !== id),
    }));
  return { crew, listed, asked, tasks, open, questions, cards, refresh, answered };
}
