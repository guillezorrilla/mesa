import type { ProjectRow } from '@mesa/core';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import type { StartTicket } from '@/features/tickets/start/startOptions';
import { TicketStartPanel } from '@/features/tickets/start/TicketStartPanel';
import { useCommand } from '@/lib/calls/useCommand';

type Props = {
  ticket: StartTicket;
  /** After a start or a saved option: the list reads again. */
  onChanged: () => void;
  onSession: (id: string) => void;
  onStarting: (starting: boolean) => void;
};

/** Start session on a ticket: the Mesa project it runs in, then that project's Ticket starts. */
export function StartFromTicket({
  projects,
  ...start
}: Omit<Props, 'onStarting'> & { projects: readonly ProjectRow[] }) {
  const [open, setOpen] = useState(false);
  // Closing would lose sight of a start that is under way, and invite a second one.
  const [starting, setStarting] = useState(false);
  const [project, setProject] = useState(projects.length === 1 ? (projects[0]?.name ?? '') : '');
  return (
    <>
      <Button size="sm" onClick={() => setOpen(true)}>
        Start session
      </Button>
      <Dialog open={open} onOpenChange={(next) => (next || !starting) && setOpen(next)}>
        <DialogContent
          data-testid="start-from-ticket"
          className="max-h-[calc(100dvh-2rem)] gap-0 overflow-y-auto p-0 sm:max-w-xl"
        >
          <DialogHeader className="px-6 pt-5 pb-3">
            <DialogTitle>Start a session on {start.ticket.label}</DialogTitle>
            <DialogDescription>{start.ticket.summary}</DialogDescription>
          </DialogHeader>
          <div className="px-6 pb-5">
            <ProjectField
              framed
              projects={projects}
              value={project}
              onChange={setProject}
              disabled={starting}
            />
          </div>
          {project && (
            <ProjectStart key={project} project={project} {...start} onStarting={setStarting} />
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}

function ProjectStart({ project, onChanged, ...start }: Props & { project: string }) {
  const read = useCommand('tickets.list', { project });
  const { data } = read;
  if (!data)
    return (
      <Muted className="border-t px-6 py-4">
        {read.error?.message ?? 'Reading how it starts sessions...'}
      </Muted>
    );
  return (
    <TicketStartPanel
      {...start}
      project={project}
      defaults={data.defaults}
      prompt={data.prompt}
      onChanged={() => {
        void read.refresh();
        onChanged();
      }}
    />
  );
}
