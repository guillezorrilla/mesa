import type { ProjectRow } from '@mesa/core';
import { useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { TicketSettingsPanel } from '@/features/tickets/TicketSettingsPanel';
import { SwitchTrackerDialog } from '@/features/tickets/tracker/SwitchTrackerDialog';
import { useCommand } from '@/lib/calls/useCommand';

/** How a session on a ticket starts in a project, picked first, and where the project tracks work. */
export function TicketSettingsDialog(props: {
  projects: readonly ProjectRow[];
  onClose: () => void;
}) {
  const { projects } = props;
  const [project, setProject] = useState(projects.length === 1 ? (projects[0]?.name ?? '') : '');
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="ticket-settings-dialog"
        size="small"
        className="max-h-[calc(100dvh-2rem)] overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle>Ticket settings</DialogTitle>
          <DialogDescription>How sessions on a ticket start in each project.</DialogDescription>
        </DialogHeader>
        <ProjectField framed projects={projects} value={project} onChange={setProject} />
        {project && <ProjectSettings key={project} project={project} />}
      </DialogContent>
    </Dialog>
  );
}

function ProjectSettings({ project }: { project: string }) {
  const read = useCommand('tickets.list', { project });
  const [switching, setSwitching] = useState(false);
  const { data } = read;
  const refresh = () => void read.refresh();
  if (!data)
    return read.error ? (
      <RetryAlert
        title="Its settings could not be read"
        message={read.error.message}
        onRetry={read.refresh}
      />
    ) : (
      <Working>Reading its settings</Working>
    );
  return (
    <>
      <TicketSettingsPanel
        project={project}
        projectPrompt={data.projectPrompt}
        prompt={data.prompt}
        defaults={data.defaults}
        tracker={data.tracker}
        following={data.views.length}
        onChanged={refresh}
        onSwitch={() => setSwitching(true)}
      />
      {switching && (
        <SwitchTrackerDialog
          project={project}
          tracker={data.tracker}
          onSwitched={() => {
            setSwitching(false);
            refresh();
          }}
          onCancel={() => setSwitching(false)}
        />
      )}
    </>
  );
}
