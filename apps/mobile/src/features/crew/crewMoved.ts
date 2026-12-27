import type { PhoneCrew, UpdateMessage } from '@mesa/core/phone';

/**
 * Whether an update the Mac pushed moves coordinator `id`'s crew: the coordinator's own pushed
 * detail changed (a worker's report reaches its conversation), a worker is in another state, or a
 * row names a worker it did not have, its first too.
 */
export const crewMoved = (
  id: string,
  crew: PhoneCrew | undefined,
  update: Pick<UpdateMessage, 'rows' | 'watched'>,
) =>
  update.rows.some(
    (row) => row.parent === id && !crew?.workers.some((worker) => worker.id === row.id),
  ) ||
  (Boolean(crew?.workers.length || crew?.tasks.length) &&
    Boolean(
      update.watched?.some((each) => each.id === id && each.detail) ||
        crew?.workers.some((worker) =>
          update.rows.some((row) => row.id === worker.id && row.state !== worker.state),
        ),
    ));
