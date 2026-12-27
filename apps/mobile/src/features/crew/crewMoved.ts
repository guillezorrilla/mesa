import type { PhoneCrew, UpdateMessage } from '@mesa/core/phone';

/**
 * Whether an update the Mac pushed moves coordinator `id`'s crew: the coordinator's own pushed
 * detail changed, a worker's state or report changed, or a worker joined or left the crew.
 */
export const crewMoved = (
  id: string,
  crew: PhoneCrew | undefined,
  update: Pick<UpdateMessage, 'rows' | 'watched'>,
) =>
  update.rows.some((row) => {
    const worker = crew?.workers.find((each) => each.id === row.id);
    if (!worker) return row.parent === id;
    return (
      (row.parent !== undefined && row.parent !== id) ||
      row.state !== worker.state ||
      row.report?.kind !== worker.report?.kind ||
      row.asking !== worker.asking
    );
  }) ||
  (Boolean(crew?.workers.length || crew?.tasks.length) &&
    Boolean(update.watched?.some((each) => each.id === id && each.detail)));
