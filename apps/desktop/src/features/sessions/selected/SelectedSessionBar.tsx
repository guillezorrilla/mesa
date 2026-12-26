import type { Agent, ProjectRow, TreeRow } from '@mesa/core';
import {
  FIXED_SHORTCUTS,
  GENERAL_PROJECT,
  projectLabel,
  recoverable,
  sessionTitle,
} from '@mesa/core/browser';
import { FilePlus, PanelLeft, PanelRight, Server } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Button } from '@/components/ui/button';
import { AutomationBanner } from '@/features/automations/AutomationBanner';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { keyCaps } from '@/lib/keyboard/shortcutKeys';
import { usePlace } from '@/lib/place/usePlace';
import { cn } from '@/lib/utils';
import type { ShownView } from '../chat/view/useSessionView';
import type { OpenDialog } from '../dialogs/SessionDialogs';
import { AlertDot } from '../pane/header/PaneSwitch';
import type { SidePaneView } from '../pane/useSidePane';
import { SessionAgentIcon } from '../state/SessionAgentIcon';
import { AgentSwitcher } from './AgentSwitcher';
import { SelectedSessionDetails } from './details/SelectedSessionDetails';

const VIEWS = [
  ['terminal', 'Terminal'],
  ['chat', 'Chat'],
] as const;

/**
 * The selected session's bar: its machine when it is on one, its project and title, details, Terminal | Chat (with a transcript
 * to show), agent, the side pane's toggle, and then `children` (its Session actions menu).
 */
export function SelectedSessionBar({
  sessionId,
  row,
  projects,
  acting,
  pane,
  onFindFile,
  onProject,
  onSessions,
  onSwap,
  onDialog,
  view,
  switching,
  onView,
  children,
}: {
  sessionId: string;
  row?: TreeRow;
  projects?: readonly ProjectRow[];
  acting: boolean;
  /** The side pane's toggle, none for a session with no panel to show. */
  pane?: SidePaneView['button'];
  /** Finds a file to open beside the session, none for one with no files. */
  onFindFile?: () => void;
  onProject?: (project: string) => void;
  onSessions?: () => void;
  onSwap: (id: string, agent: Agent) => void;
  onDialog: (dialog: OpenDialog) => void;
  /** How the session shows, none when it can only show its terminal. */
  view?: ShownView;
  /** A view switch runs (ADR-0029): the control shows where it goes, and waits. */
  switching?: boolean;
  onView: (view: ShownView) => void;
  children?: ReactNode;
}) {
  const { machine } = usePlace();
  const PaneIcon = pane?.left ? PanelLeft : PanelRight;
  return (
    <div
      data-testid="selected-session"
      className="@container flex min-h-12 shrink-0 border-b bg-card/40 text-sm"
    >
      <div className="flex min-w-0 flex-1 items-center gap-1 px-2 @md:gap-2 @md:px-4">
        {machine && (
          <>
            <span data-testid="session-machine" className="flex min-w-0 items-center gap-1.5">
              <Server aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
              <span className="truncate">{machine}</span>
            </span>
            <span className="text-muted-foreground">/</span>
          </>
        )}
        <Button
          variant="ghost"
          size="sm"
          className="hidden min-w-0 shrink px-0 text-muted-foreground @md:inline-flex"
          onClick={() =>
            row?.project && row.project !== GENERAL_PROJECT && onProject
              ? onProject(row.project)
              : onSessions?.()
          }
        >
          <span className="truncate">{projectLabel(row?.project ?? null)}</span>
        </Button>
        <span className="hidden text-muted-foreground @md:inline">/</span>
        {row?.managed && <BotMark bot={row.bot} />}
        {/* A bot's name is short and says whose chat it is: it never shrinks to nothing. */}
        <span
          className={cn(
            'truncate font-medium',
            row?.managed && row.home ? 'max-w-40 shrink-0' : 'min-w-12',
          )}
        >
          {row ? sessionTitle(row) : sessionId}
        </span>
        {row?.managed && row.automation && <AutomationBanner rule={row.automation.rule} />}
        {row?.managed && (
          <SelectedSessionDetails
            key={row.id}
            row={row}
            projectPath={projects?.find((project) => project.name === row.project)?.path}
          />
        )}
        <span className="ml-auto" />
        {switching && (
          <span role="status" className="text-xs text-muted-foreground">
            Switching
          </span>
        )}
        {view && (
          <SegmentedControl
            label="Session view"
            options={VIEWS}
            value={view}
            disabled={switching}
            onChange={onView}
          />
        )}
        {row?.managed &&
        row.kind === 'interactive' &&
        row.agent !== 'terminal' &&
        !row.background ? (
          <AgentSwitcher
            row={row}
            disabled={acting}
            onSwap={(agent) => onSwap(row.id, agent)}
            onHandoff={(agent) => onDialog({ kind: 'handoff', row, agent })}
          />
        ) : (
          <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
            <SessionAgentIcon agent={row?.agent} decorative className="size-3.5 opacity-100" />
            {row?.agent}
          </span>
        )}
        {row && recoverable(row) && (
          <span className="text-xs text-state-waiting">Terminal ended</span>
        )}
        {onFindFile && (
          <IconButton
            label={`Open file (${keyCaps(FIXED_SHORTCUTS.goToFile).join('')})`}
            icon={FilePlus}
            // Beside a tight bar the pane is open, with its own.
            className="hidden @md:inline-flex"
            onClick={onFindFile}
          />
        )}
        {pane && (
          <Button
            variant={pane.open ? 'secondary' : 'ghost'}
            size="icon-sm"
            className={cn('relative', pane.open && 'hidden @md:inline-flex')}
            aria-label={pane.alert ? `Side pane, ${pane.alert}` : 'Side pane'}
            aria-pressed={pane.open}
            title={pane.open ? 'Close the side panels' : 'Open the side panels'}
            onClick={pane.toggle}
          >
            <PaneIcon aria-hidden />
            {pane.alert && <AlertDot />}
          </Button>
        )}
        {children}
      </div>
    </div>
  );
}
