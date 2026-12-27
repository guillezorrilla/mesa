import { type ReactNode, Suspense } from 'react';
import { BusyScreen } from '@/components/BusyScreen';
import { useMacRead } from '../mac/useMacRead';
import { type Selection, WorkFilters } from '../work/WorkFilters';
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
  return (
    <Suspense
      fallback={
        <BusyScreen
          label="Reading its tickets..."
          header={
            <>
              {header}
              <WorkFilters project={project} />
            </>
          }
        />
      }
    >
      <TicketList
        project={project}
        tickets={answer}
        query={query}
        header={header}
        refreshing={refreshing}
        onRefresh={pull}
      />
    </Suspense>
  );
}
