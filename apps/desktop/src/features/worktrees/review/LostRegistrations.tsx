import type { WorktreeRow } from '@mesa/core';
import { counted, worktreeName } from '@mesa/core/browser';
import { Checkbox } from '@/components/ui/checkbox';

/** The registrations whose folder is gone, forgotten together or not. */
export function LostRegistrations(props: {
  lost: readonly WorktreeRow[];
  checked: boolean;
  onCheck: (on: boolean) => void;
}) {
  const { lost } = props;
  const label = `Forget ${counted(lost.length, 'lost registration')}`;
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the Checkbox inside is its control
    <label className="flex items-center gap-3 rounded-md border border-dashed px-3 py-2.5">
      <Checkbox
        aria-label={label}
        checked={props.checked}
        onCheckedChange={(on) => props.onCheck(on === true)}
      />
      <span className="min-w-0 space-y-0.5">
        <span className="block text-sm">{label}</span>
        <span className="block text-xs text-muted-foreground [overflow-wrap:anywhere]">
          <span className="font-mono">
            {lost.map((tree) => tree.branch ?? worktreeName(tree)).join(', ')}
          </span>
          : {lost.length === 1 ? 'its folder is' : 'their folders are'} already gone. Frees nothing.
        </span>
      </span>
    </label>
  );
}
