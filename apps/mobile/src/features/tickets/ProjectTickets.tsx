import { type ReactNode, useDeferredValue } from 'react';
import { useMacRead } from '../mac/useMacRead';
import type { Selection } from '../work/WorkFilters';
import { TicketList } from './TicketList';

/** `project`'s followed tickets under `header`, pulled to read again; key it by project. */
export function ProjectTickets({
  project,
  header,
  query,
}: {
  project: Selection;
  header?: ReactNode;
  query: string;
}) {
  const { answer, pull, refreshing } = useMacRead({ method: 'tickets', project: project.value });
  // Keep the same list header and open picker while the first answer is pending.
  const tickets = useDeferredValue(answer, null);
  return (
    <TicketList
      project={project}
      tickets={tickets}
      query={query}
      header={header}
      refreshing={refreshing}
      onRefresh={pull}
    />
  );
}
