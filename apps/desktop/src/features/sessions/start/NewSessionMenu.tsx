import type { ProjectRow } from '@mesa/core';
import { Bot, FileInput, Link, Plus, TerminalSquare } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useBotsContext } from '@/features/bots/useBots';
import { useSignInContext } from '@/features/organization/useSignIn';
import { LiveActions } from '@/lib/place/LiveActions';
import type { SessionPreset } from './useStartSession';

/**
 * The title bar's + menu: a session in any project that exists, a terminal in the project in view
 * (else the first that exists), a session from a share, a new or imported bot, or a General session.
 */
export function NewSessionMenu(props: {
  projects: readonly ProjectRow[] | undefined;
  /** The project in view, when it is listed. */
  current?: string;
  canStart: boolean;
  onStart: (preset: SessionPreset) => void;
  onFromShare: () => void;
}) {
  const { projects, onStart } = props;
  const bots = useBotsContext();
  const signIn = useSignInContext();
  return (
    <DropdownMenu>
      <LiveActions>
        <DropdownMenuTrigger asChild>
          <Button variant="secondary" size="icon-sm" aria-label="New session">
            <Plus aria-hidden className="size-4" />
          </Button>
        </DropdownMenuTrigger>
      </LiveActions>
      <DropdownMenuContent align="start" className="w-60">
        <DropdownMenuLabel>Recent projects</DropdownMenuLabel>
        {projects
          ?.filter((entry) => entry.exists)
          .map((entry) => (
            <DropdownMenuItem
              key={entry.name}
              disabled={signIn?.locked}
              onSelect={() => onStart({ project: entry.name })}
            >
              {entry.label}
            </DropdownMenuItem>
          ))}
        {props.canStart && (
          <DropdownMenuItem
            onSelect={() =>
              onStart({
                project: props.current ?? projects?.find((entry) => entry.exists)?.name,
                location: 'terminal',
              })
            }
          >
            <TerminalSquare aria-hidden className="size-4" /> Open terminal
          </DropdownMenuItem>
        )}
        {props.canStart && (
          <DropdownMenuItem onSelect={props.onFromShare}>
            <Link aria-hidden className="size-4" /> From a share link
          </DropdownMenuItem>
        )}
        <DropdownMenuSeparator />
        {bots && !bots.off && (
          <>
            <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'new' })}>
              <Bot aria-hidden className="size-4" /> New bot
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'import' })}>
              <FileInput aria-hidden className="size-4" /> Import a bot
            </DropdownMenuItem>
          </>
        )}
        <DropdownMenuItem
          className="flex-col items-start gap-0"
          disabled={signIn?.locked}
          onSelect={() => onStart({ general: true })}
        >
          General Session <span className="text-xs text-muted-foreground">No project context</span>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
