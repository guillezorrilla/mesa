import type { Config, DoctorReport } from '@mesa/core';
import { FeedbackDialog } from '@/features/feedback/FeedbackDialog';
import { KeyboardShortcutsDialog } from '@/features/help/KeyboardShortcutsDialog';
import { PhoneBetaOffer } from '@/features/phone/PhoneBetaDialog';
import type { SettingsCategory } from '@/features/settings/categories';
import { SettingsDialog } from '@/features/settings/SettingsDialog';
import { UsageDialog } from '@/features/usage/UsageDialog';
import type { CommandState } from '@/lib/calls/useCommand';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { Overlay } from './navigation/navigation';

/**
 * The dialogs that open over the current view: Keyboard shortcuts, Settings, Usage, Feedback, and
 * the one-time iPhone beta offer.
 */
export function WorkspaceOverlays(props: {
  overlay: Overlay | undefined;
  onOverlay: (overlay: Overlay | undefined) => void;
  /** Where Settings opens; its first page when unset. */
  settings: { category: SettingsCategory; project?: string } | undefined;
  config: CommandState<Config>;
  doctor: CommandState<DoctorReport>;
  /** Reloads the project list. */
  onProjectsChanged: () => void;
  navigate: (view: WorkspaceView) => void;
  /** The screen in view, which feedback says it was written from. */
  screen: WorkspaceView['kind'];
  onReplayTour: () => void;
  /** Whether the workspace is settled enough to offer the iPhone beta: loaded, past onboarding. */
  offerPhoneBeta: boolean;
  openSettings: (category: SettingsCategory) => void;
}) {
  const { overlay, onOverlay, config, doctor, navigate } = props;
  return (
    <>
      <KeyboardShortcutsDialog
        open={overlay === 'shortcuts'}
        onOpenChange={(open) => onOverlay(open ? 'shortcuts' : undefined)}
        shortcuts={config.data?.shortcuts}
        // The bots' keys read them too.
        onChanged={() => void config.refreshEverywhere()}
      />
      <SettingsDialog
        open={overlay === 'settings'}
        onOpenChange={(open) => onOverlay(open ? 'settings' : undefined)}
        category={props.settings?.category}
        project={props.settings?.project}
        doctor={doctor.data}
        doctorBusy={doctor.busy}
        onRecheck={() => void doctor.refresh()}
        onNavigate={(kind) => navigate({ kind })}
        onChanged={() => {
          void config.refresh();
          // A project's terminal theme override reaches its sessions through the project list.
          props.onProjectsChanged();
        }}
        onReplayTour={props.onReplayTour}
      />
      <UsageDialog
        open={overlay === 'usage'}
        onOpenChange={(open) => onOverlay(open ? 'usage' : undefined)}
        onSession={(id) => navigate({ kind: 'session', id })}
      />
      {overlay === 'feedback' && (
        <FeedbackDialog from={props.screen} onClose={() => onOverlay(undefined)} />
      )}
      <PhoneBetaOffer
        config={config.data}
        allowed={props.offerPhoneBeta && !overlay}
        onChanged={() => void config.refresh()}
        onPhoneSettings={() => props.openSettings('phone')}
      />
    </>
  );
}
