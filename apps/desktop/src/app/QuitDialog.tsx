import { ActionDialog } from '@/components/layout/ActionDialog';
import type { QuitBackup } from './useCloseGuard';

const BACKUP = {
  running: 'Taking a backup first...',
  missing: 'The backup failed or takes long. You can quit without it.',
};

/** Asks before Mesa quits: agent sessions keep running after it closes. */
export function QuitDialog(props: {
  /** The backup taken before it quits, once the person said yes. */
  backup?: QuitBackup;
  onQuit: () => void;
  onCancel: () => void;
}) {
  const { backup } = props;
  return (
    <ActionDialog
      testId="quit-dialog"
      title="Quit Mesa?"
      description="Agent sessions keep running after the app closes."
      submit={{
        label: backup === 'missing' ? 'Quit without a backup' : 'Quit Mesa',
        testId: 'confirm-quit',
        disabled: backup === 'running',
      }}
      onSubmit={props.onQuit}
      onCancel={props.onCancel}
    >
      <p className="text-sm" role="status">
        {backup ? BACKUP[backup] : 'You can return to your sessions when you reopen Mesa.'}
      </p>
    </ActionDialog>
  );
}
