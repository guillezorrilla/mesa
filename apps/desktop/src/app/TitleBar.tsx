import type { DoctorReport, ProjectRow } from '@mesa/core';
import type { SidebarTabId } from '@mesa/core/browser';
import { Coffee, DollarSign, Search } from 'lucide-react';
import type { RefObject } from 'react';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import { HelpMenu } from '@/features/help/HelpMenu';
import { RulesNote } from '@/features/machines/RulesNote';
import { type HiddenCount, NotificationsMenu } from '@/features/notifications/NotificationsMenu';
import { ProfileMenu } from '@/features/profile/ProfileMenu';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import { PortsMenu } from '@/features/sessions/PortsMenu';
import { NewSessionMenu } from '@/features/sessions/start/NewSessionMenu';
import type { SessionPreset } from '@/features/sessions/start/useStartSession';
import type { SettingsCategory } from '@/features/settings/categories';
import { usePlace } from '@/lib/place/usePlace';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import mesaLogo from '../../src-tauri/icons/128x128.png';
import type { Overlay } from './navigation/navigation';

/** The window's title bar, a drag region: the name, search, new session, the menus, and the profile. */
export function TitleBar(props: {
  view: WorkspaceView;
  navigate: (view: WorkspaceView) => void;
  overlay: Overlay | undefined;
  onOverlay: (overlay: Overlay | undefined) => void;
  onSettings: (category: SettingsCategory) => void;
  searchShortcut: string;
  onSearch: () => void;
  projects: readonly ProjectRow[] | undefined;
  /** The project in view, when it is listed. */
  currentProject?: string;
  canStart: boolean;
  onNewSession: (preset: SessionPreset) => void;
  onFromShare: () => void;
  doctor: DoctorReport | undefined;
  onRecheck: () => Promise<void>;
  profileMenu: RefObject<HTMLDetailsElement | null>;
  /** The app holds the Mac's idle-sleep assertion (Keep awake). */
  awake: boolean;
  /** Hidden sidebar tabs' counts, shown in the Inbox, and what opens one. */
  hiddenCounts?: HiddenCount[];
  onTab?: (tab: SidebarTabId) => void;
}) {
  const { view, navigate } = props;
  const { machine, known } = usePlace();
  return (
    <header
      data-tauri-drag-region="deep"
      className="relative z-40 flex h-12 shrink-0 select-none items-center gap-3 border-b bg-sidebar pr-4 pl-20"
    >
      <h1
        data-testid="app-name"
        className="flex shrink-0 items-center gap-2 font-semibold tracking-tight"
      >
        <img src={mesaLogo} alt="" aria-hidden className="size-10 object-contain" />
        Mesa
      </h1>
      <div className="flex min-w-0 flex-1 items-center justify-center gap-3">
        <Button
          variant="outline"
          size="sm"
          data-testid="search-trigger"
          className="min-w-0 w-44 shrink justify-between rounded-full bg-card/80 text-muted-foreground sm:w-72"
          onClick={props.onSearch}
        >
          <span className="flex items-center gap-2">
            <Search aria-hidden className="size-4" /> Search Mesa
          </span>
          <Kbd shortcut={props.searchShortcut} />
        </Button>
        <NewSessionMenu
          projects={props.projects}
          current={props.currentProject}
          canStart={props.canStart}
          onStart={props.onNewSession}
          onFromShare={props.onFromShare}
        />
      </div>
      <nav aria-label="Workspace shortcuts" className="ml-auto flex shrink-0 items-center gap-2">
        {props.awake && (
          <span
            role="img"
            data-testid="keep-awake"
            aria-label="Keeping the Mac awake"
            title="Keeping the Mac awake"
            className="flex size-8 items-center justify-center text-muted-foreground"
          >
            <Coffee aria-hidden className="size-4" />
          </span>
        )}
        <PortsMenu onSession={(id) => navigate({ kind: 'session', id })} />
        {(
          [
            ['Impact', COMMAND_ICONS.impact, 'impact', 'impact'],
            ['Cost', DollarSign, 'usage', 'cost'],
            ['Office', COMMAND_ICONS.office, 'office', 'office'],
          ] as const
        ).map(([label, Icon, kind, id]) => (
          <Button
            key={id}
            variant="ghost"
            size="icon-sm"
            data-testid={`nav-${id}`}
            aria-label={label}
            aria-current={view.kind === kind ? 'page' : undefined}
            title={label}
            className="text-muted-foreground hover:text-foreground"
            onClick={() => navigate({ kind })}
          >
            <Icon aria-hidden className="size-4" />
          </Button>
        ))}
        <HelpMenu
          onShortcuts={() => props.onOverlay('shortcuts')}
          onReference={() => navigate({ kind: 'help' })}
          onFeedback={() => props.onOverlay('feedback')}
          onAbout={() => navigate({ kind: 'about' })}
        />
        <NotificationsMenu
          open={props.overlay === 'inbox'}
          onOpenChange={(open) => props.onOverlay(open ? 'inbox' : undefined)}
          onSession={(id) => navigate({ kind: 'session', id })}
          onDoctor={() => navigate({ kind: 'doctor' })}
          onAutomations={() => navigate({ kind: 'automations' })}
          onUsage={() => navigate({ kind: 'usage' })}
          onSettings={() => props.onSettings('notifications')}
          onRecheck={props.onRecheck}
          doctor={props.doctor}
          session={view.kind === 'session' ? view.id : undefined}
          hiddenCounts={props.hiddenCounts}
          onTab={props.onTab}
        />
      </nav>
      {machine && <RulesNote company={known?.company} />}
      <ProfileMenu
        ref={props.profileMenu}
        doctor={props.doctor}
        onSettings={() => navigate({ kind: 'preferences' })}
      />
    </header>
  );
}
