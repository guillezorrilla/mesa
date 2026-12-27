import type { CallResult } from '@mesa/core/phone';
import { use } from 'react';
import { ErrorNote } from '@/components/ErrorNote';
import { Screen } from '@/components/Screen';
import { Text } from '@/components/ui/text';
import { useKept } from '@/lib/useKept';
import type { MacRead } from '../mac/tryCall';
import { ProjectTickets } from './ProjectTickets';
import type { TicketProps } from './TicketsScreen';

/** Keep the chosen project across visits while the Mac still lists it. */
export function TicketsBody({
  projects,
  header,
  query,
  onProjectChange,
}: TicketProps & {
  projects: Promise<MacRead<CallResult<'projects'>>>;
}) {
  const { result, error } = use(projects);
  const listed = result?.projects ?? [];
  const [kept, setProject] = useKept('tickets.project');
  // The project last picked, while the Mac still lists it; else the Mac's first choice.
  const project = listed.some((p) => p.name === kept) ? kept : listed[0]?.name;
  if (!project)
    return (
      <Screen header={header}>
        {error ? (
          <ErrorNote text={error} />
        ) : (
          <Text variant="muted">Your Mac lists no projects.</Text>
        )}
      </Screen>
    );
  // Preserve the Mac's pin order. The phone doesn't receive pin flags.
  const choices = listed.map(({ name, label }) => ({ value: name, label }));
  return (
    <ProjectTickets
      key={project}
      project={{
        choices,
        value: project,
        onChange: (next) => {
          if (next !== project) onProjectChange();
          setProject(next);
        },
      }}
      header={header}
      query={query}
    />
  );
}
