import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Checkbox } from '@/components/ui/checkbox';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import type { Bots } from '../useBots';

/** Asks before a group goes: a team goes with its bots unless the person keeps them. */
export function RemoveGroupDialog({ bots, id }: { bots: Bots; id: string }) {
  const group = bots.groups.find((each) => each.id === id);
  const call = useCall();
  const { act, acting } = useAct();
  const [botsToo, setBotsToo] = useState(group?.team ?? false);
  const [error, setError] = useState<string>();
  if (!group) return null;
  const remove = () =>
    act(async () => {
      const removed = await call(botsToo ? 'bots.teamRemove' : 'bots.groupRemove', { id });
      if (!removed.ok) {
        setError(removed.error.message);
        return undefined;
      }
      await bots.refresh();
      bots.closeDialog();
      bots.openView({ kind: 'sessions' });
      const { warning } = removed.data;
      return warning ? { text: warning, tone: 'alert' } : undefined;
    });
  return (
    <ActionDialog
      testId="remove-group"
      title={`Remove ${group.name}?`}
      description={
        botsToo
          ? 'What was said in it is deleted, and its bots stop and go. Their memory notes stay in your vault.'
          : 'What was said in it is deleted and its turns stop. Its bots stay, with their memory.'
      }
      error={error}
      submit={{
        label: 'Remove',
        testId: 'confirm-remove-group',
        disabled: acting,
        variant: 'destructive',
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() => void remove()}
    >
      {group.team && (
        // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control
        <label className="flex items-center gap-2.5 text-sm">
          <Checkbox
            data-testid="remove-team-bots"
            checked={botsToo}
            onCheckedChange={(on) => setBotsToo(on === true)}
          />
          Remove its bots too
        </label>
      )}
    </ActionDialog>
  );
}
