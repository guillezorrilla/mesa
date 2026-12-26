import { type ReactNode, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';

/** Runs `go` now, or once the person agrees to lose what is unsaved. */
export type Leave = (go: () => void) => void;

/**
 * Asks before the open document's unsaved edits are lost: `leave` goes at once with nothing unsaved,
 * else `dialog` asks first, and `onDiscard` hears that they were dropped.
 */
export function useLeaveDocument(props: { dirty: boolean; onDiscard: () => void }): {
  leave: Leave;
  dialog: ReactNode;
} {
  const [pending, setPending] = useState<() => void>();
  return {
    leave: (go) => (props.dirty ? setPending(() => go) : go()),
    dialog: pending && (
      <ActionDialog
        testId="file-leave-dialog"
        title="Discard unsaved changes?"
        description="Save or discard the open document before leaving it."
        submit={{
          label: 'Discard changes',
          testId: 'confirm-file-leave',
          disabled: false,
          variant: 'destructive',
        }}
        onSubmit={() => {
          props.onDiscard();
          pending();
          setPending(undefined);
        }}
        onCancel={() => setPending(undefined)}
      >
        <p className="text-sm">Unsaved edits will be lost.</p>
      </ActionDialog>
    ),
  };
}
