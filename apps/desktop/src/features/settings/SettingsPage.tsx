import type { DoctorReport } from '@mesa/core';
import { MachinesSettingsPanel } from '@/features/machines/MachinesSettingsPanel';
import { OrganizationPanel } from '@/features/organization/OrganizationPanel';
import { AgentSettingsPanel } from './agents/AgentSettingsPanel';
import type { SettingsCategory } from './categories';
import { ConnectionSettingsPanel } from './connections/ConnectionSettingsPanel';
import { DecisionSettingsPanel } from './decisions/DecisionSettingsPanel';
import { FilesSettingsPanel } from './files/FilesSettingsPanel';
import { AdvancedSettingsPanel } from './general/AdvancedSettingsPanel';
import { GeneralSettingsPanel } from './general/GeneralSettingsPanel';
import { LibrarySettingsPanel } from './library/LibrarySettingsPanel';
import { NotificationSettingsPanel } from './notifications/NotificationSettingsPanel';
import { PhonePushSection } from './phone/PhonePushSection';
import { PhoneSettingsPanel } from './phone/PhoneSettingsPanel';
import { ProjectSettingsPanel } from './project/ProjectSettingsPanel';
import { SessionSettingsPanel } from './sessions/SessionSettingsPanel';
import { SharingSettingsPanel } from './sharing/SharingSettingsPanel';
import { TerminalSettingsPanel } from './terminal/TerminalSettingsPanel';
import { WorktreeSettingsPanel } from './worktrees/WorktreeSettingsPanel';

/** Screens the settings window hands off to; it closes first. */
export type SettingsDestination =
  | 'doctor'
  | 'prompts'
  | 'shortcuts'
  | 'backup'
  | 'usage'
  | 'company';

/** One category's rows. */
export function SettingsPage(props: {
  id: SettingsCategory;
  go: (to: SettingsDestination) => void;
  project?: string;
  doctor?: DoctorReport;
  doctorBusy: boolean;
  onRecheck: () => void;
  onOpenChange: (open: boolean) => void;
  onReplayTour: () => void;
  onChanged: () => void;
}) {
  const { go } = props;
  return {
    general: (
      <GeneralSettingsPanel
        doctor={props.doctor}
        doctorBusy={props.doctorBusy}
        onRecheck={props.onRecheck}
        onDoctor={() => go('doctor')}
        onBotsTour={() => props.onOpenChange(false)}
        onReplayTour={() => {
          props.onOpenChange(false);
          props.onReplayTour();
        }}
      />
    ),
    organization: <OrganizationPanel onGuide={() => go('company')} />,
    sessions: <SessionSettingsPanel onSavedPrompts={() => go('prompts')} />,
    terminal: <TerminalSettingsPanel onShortcuts={() => go('shortcuts')} />,
    files: <FilesSettingsPanel />,
    git: <WorktreeSettingsPanel />,
    projects: <ProjectSettingsPanel project={props.project} onChanged={props.onChanged} />,
    notifications: <NotificationSettingsPanel />,
    agents: <AgentSettingsPanel doctor={props.doctor} />,
    connections: <ConnectionSettingsPanel />,
    machines: <MachinesSettingsPanel onOpen={() => props.onOpenChange(false)} />,
    phone: (
      <>
        <PhoneSettingsPanel />
        <PhonePushSection />
      </>
    ),
    sharing: <SharingSettingsPanel />,
    library: <LibrarySettingsPanel />,
    decisions: <DecisionSettingsPanel />,
    advanced: <AdvancedSettingsPanel onBackup={() => go('backup')} onUsage={() => go('usage')} />,
  }[props.id];
}
