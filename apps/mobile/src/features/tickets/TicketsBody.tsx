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
  // The Mac sends pinned projects first, then recent ones. Show each once, with the rest in name order.
  const first = listed.slice(0, 2);
  const others = listed.slice(2).sort((a, b) => a.label.localeCompare(b.label));
  const choices = [...first, ...others].map((p, index) => ({
    value: p.name,
    label: p.label,
    heading:
      others.length && index === 0
        ? 'Pinned or recent'
        : index === 2
          ? 'Other projects'
          : undefined,
  }));
  return (
    <ProjectTickets
      key={project}
      project={{
        choices,
        value: project,
        onChange: (next) => {
          if (next !== project) {
            onProjectChange();
            setProject(next);
          }
        },
      }}
      header={header}
      query={query}
    />
  );
}
