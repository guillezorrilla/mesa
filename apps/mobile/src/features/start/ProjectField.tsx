import type { CallResult } from '@mesa/core/phone';
import Folder from 'lucide-react-native/icons/folder';
import { use } from 'react';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { InfoRow } from '@/components/InfoRow';
import { SheetPicker } from '@/components/SheetPicker';
import { Text } from '@/components/ui/text';
import type { MacRead } from '../mac/tryCall';

/** The project to start on, fixed when the session starts from a ticket. */
export function ProjectField({
  projects,
  value,
  locked,
  onChange,
}: {
  projects: Promise<MacRead<CallResult<'projects'>>>;
  value?: string;
  /** Starting from a ticket, the project whose Tickets list it is. */
  locked: boolean;
  onChange: (project: string) => void;
}) {
  const { result, error } = use(projects);
  const listed = result?.projects ?? [];
  return (
    <>
      {error ? <ErrorNote text={error} /> : null}
      {locked ? (
        <InfoRow
          label="Project"
          value={listed.find((p) => p.name === value)?.label ?? value ?? ''}
        />
      ) : listed.length ? (
        <CardGroup>
          <SheetPicker
            variant="row"
            icon={Folder}
            label="Project"
            choices={listed.map((p) => ({ value: p.name, label: p.label }))}
            searchLabel="Find a project"
            placeholder="Choose a project"
            value={value}
            onChange={(project) => {
              if (project) onChange(project);
            }}
          />
        </CardGroup>
      ) : error ? null : (
        <Text variant="muted">Your Mac lists no projects.</Text>
      )}
    </>
  );
}
