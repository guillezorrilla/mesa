import type { ProjectRow } from '@mesa/core';
import { Plus, SlidersHorizontal, TerminalSquare } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useSignInContext } from '@/features/organization/useSignIn';
import { StartChooser } from '@/features/tickets/start/StartChooser';
import { useNavigate } from '@/lib/window/useNavigate';
import type { SessionLocation } from './useStartSession';

/**
 * A project's + menu: a session in its own worktree or a terminal, each at once, or the start
 * chooser on the project, with no ticket; the session that starts is then shown.
 */
export function ProjectNewSessionMenu(props: {
  project: ProjectRow;
  /** Every project the chooser can start in instead. */
  projects: readonly ProjectRow[];
  onStart: (kind: SessionLocation) => void;
}) {
  const { project } = props;
  const signIn = useSignInContext();
  const navigate = useNavigate();
  const [choosing, setChoosing] = useState(false);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <IconButton
            label={`New session in ${project.label}`}
            icon={Plus}
            size="icon-xs"
            disabled={signIn?.locked}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => props.onStart('own')}>
            <Plus aria-hidden className="size-4" />
            New session
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => props.onStart('terminal')}>
            <TerminalSquare aria-hidden className="size-4" />
            New terminal
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setChoosing(true)}>
            <SlidersHorizontal aria-hidden className="size-4" />
            New session with options...
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {choosing && (
        <StartChooser
          projects={props.projects}
          project={project.name}
          onStarted={(id) => {
            setChoosing(false);
            navigate?.({ kind: 'session', id });
          }}
          onClose={() => setChoosing(false)}
        />
      )}
    </>
  );
}
