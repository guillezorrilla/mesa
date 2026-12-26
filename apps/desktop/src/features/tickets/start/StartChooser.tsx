import type { ProjectRow } from '@mesa/core';
import { CornerDownLeft } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { TrackerIcon } from '../tracker/TrackerIcon';
import { TRACKERS } from '../tracker/trackers';
import { CheckRow } from './CheckRow';
import type { StartTicket } from './startTicket';
import { useStartChosen } from './useStartChosen';
import { useLastProject, useTicketDefaults } from './useStartDefaults';

type Picker = 'project' | 'agent';
/** The keys that open a picker. */
const HOTKEYS: Record<string, Picker> = { p: 'project', a: 'agent' };

/**
 * The start chooser (CONTEXT.md): where a session starts and with which agent, on a ticket or on
 * none. A ticket's project is the one its scope last started in, and what the project's ticket
 * settings say is ticked. P and A open the pickers, and Enter starts from anywhere but Cancel and Try again.
 */
export function StartChooser(props: {
  projects: readonly ProjectRow[];
  /** The project it starts in until another is picked. */
  project?: string;
  ticket?: StartTicket;
  /** A start ended, done or failed: its ticket may have changed. */
  onTried?: () => void;
  onStarted: (session: string) => void;
  onClose: () => void;
}) {
  const { projects, ticket } = props;
  const startChosen = useStartChosen();
  const last = useLastProject(ticket?.scope);
  const [picked, setPicked] = useState(props.project);
  const known = (name: string | null | undefined) => projects.find((each) => each.name === name);
  const project = known(picked) ?? known(last) ?? (projects.length === 1 ? projects[0] : undefined);
  const { defaults, retry } = useTicketDefaults(ticket && project?.name);
  const defaultAgent = useAgentOf(project);
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  // What was ticked here; until then the project's settings say.
  const [ticked, setTicked] = useState<{ worktree?: boolean; move?: boolean }>({});
  const worktree = ticked.worktree ?? defaults?.start !== 'checkout';
  const move = ticked.move ?? defaults?.progress ?? false;
  const [include, setInclude] = useState(true);
  const [open, setOpen] = useState<Picker>();
  const [starting, setStarting] = useState(false);
  const progresses = ticket && TRACKERS[ticket.provider].progress;
  const ready = !!project?.exists && (!ticket || !!defaults);

  const start = async () => {
    if (!ready || starting) return;
    setStarting(true);
    try {
      const session = await startChosen({
        project: project.name,
        agent: runsWith.agent || undefined,
        model: runsWith.model || undefined,
        worktree,
        ...(ticket && defaults
          ? { ticket: { of: ticket, include, move: !!progresses && move, defaults } }
          : {}),
      });
      if (session) props.onStarted(session);
    } finally {
      setStarting(false);
      props.onTried?.();
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === 'Enter') {
      if ((event.target as HTMLElement).closest('[data-own-enter]')) return;
      event.preventDefault();
      // Held since it picked a row, it does not start too.
      if (!event.repeat) void start();
      return;
    }
    const picker = HOTKEYS[event.key.toLowerCase()];
    if (!picker || starting) return;
    // Or the letter lands in the picker's search.
    event.preventDefault();
    setOpen(picker);
  };
  const row = (picker: Picker, hotkey: string) => ({
    hotkey,
    open: open === picker,
    onOpenChange: (to: boolean) => setOpen(to ? picker : undefined),
    disabled: starting,
  });
  const place = worktree
    ? `Its own folder and branch, named ${ticket ? `from ${TRACKERS[ticket.provider].shortKey(ticket.key)}` : 'by Mesa'}`
    : 'Off: works in the project folder, on its branch';
  return (
    // Closing would lose sight of a start that is under way, and invite a second one.
    <Dialog open onOpenChange={(to) => !to && !starting && props.onClose()}>
      <DialogContent
        data-testid="start-chooser"
        aria-describedby={undefined}
        showCloseButton={false}
        size="small"
        className="gap-0 rounded-xl bg-popover p-0 shadow-2xl"
        onKeyDown={onKeyDown}
        // Not the first row, so a key is heard before anything is chosen.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          (event.currentTarget as HTMLElement).focus();
        }}
      >
        <DialogTitle className="flex min-w-0 items-center gap-2 px-4 pt-3.5 pb-2 font-medium text-[13px] leading-5">
          {ticket ? (
            <>
              <TrackerIcon tracker={ticket.provider} className="shrink-0" />
              <span className="shrink-0 font-mono font-normal text-muted-foreground text-xs">
                {TRACKERS[ticket.provider].shortKey(ticket.key)}
              </span>
              <span className="truncate" title={ticket.summary}>
                {ticket.summary}
              </span>
            </>
          ) : (
            'New session'
          )}
        </DialogTitle>
        <div className="grid min-w-0 gap-px px-2 pb-2">
          <ProjectField
            {...row('project', 'P')}
            projects={projects}
            lastUsed={last ?? undefined}
            value={project?.name ?? ''}
            onChange={setPicked}
          />
          <ModelField
            {...row('agent', 'A')}
            label="Agent"
            agents="session"
            defaultAgent={defaultAgent}
            value={runsWith}
            onChange={setRunsWith}
          />
          <TooltipProvider>
            <Tooltip>
              <TooltipTrigger asChild>
                <CheckRow
                  label="Worktree"
                  description={place}
                  checked={worktree}
                  disabled={starting}
                  onChange={(to) => setTicked((was) => ({ ...was, worktree: to }))}
                />
              </TooltipTrigger>
              <TooltipContent align="start" alignOffset={32} className="max-w-none">
                {place}
              </TooltipContent>
            </Tooltip>
          </TooltipProvider>
          {ticket && (
            <>
              <hr className="mx-2 my-1" />
              <CheckRow
                label="Include ticket"
                checked={include}
                disabled={starting}
                onChange={setInclude}
              />
              {progresses && (
                <CheckRow
                  label="Move to In progress"
                  checked={move}
                  disabled={starting}
                  onChange={(to) => setTicked((was) => ({ ...was, move: to }))}
                />
              )}
            </>
          )}
          <ErrorLine className="px-2 pt-1 text-xs">
            {project && !project.exists ? (
              `The folder of ${project.label} is missing: pick another project.`
            ) : retry ? (
              <>
                Could not read the ticket settings of {project?.label}.{' '}
                <button type="button" data-own-enter className="underline" onClick={retry}>
                  Try again
                </button>
              </>
            ) : undefined}
          </ErrorLine>
        </div>
        <div className="flex justify-end gap-1.5 border-t px-3 py-2.5">
          <Button
            variant="ghost"
            size="sm"
            data-own-enter
            className="text-muted-foreground"
            disabled={starting}
            onClick={props.onClose}
          >
            Cancel
          </Button>
          <Button
            size="sm"
            className="min-w-33"
            data-testid="start-chosen"
            disabled={!ready}
            aria-busy={starting}
            onClick={() => void start()}
          >
            {starting ? 'Starting...' : 'Start session'}
            {starting ? (
              <Spinner className="size-3.5 opacity-70" />
            ) : (
              <CornerDownLeft aria-hidden className="size-3.5 opacity-70" />
            )}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
