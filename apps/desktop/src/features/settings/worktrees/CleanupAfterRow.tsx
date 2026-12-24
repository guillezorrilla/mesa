import { Clock } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { CleanupAfterField, cleanupWord } from '@/features/worktrees/cleanup/CleanupAfterField';
import { Held } from '../Held';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';

/** `worktrees.cleanupAfterDays`: when Mesa removes a finished worktree by itself. */
export function CleanupAfterRow() {
  const { config, acting, save } = useSettings();
  const now = config.worktrees.cleanupAfterDays;
  return (
    <SettingRow
      icon={Clock}
      title="Remove finished worktrees by itself"
      description="Merged, no session, nothing uncommitted and idle that long. Pinned worktrees, and any opened in the last day, always stay."
      keywords="cleanup days idle automatic"
    >
      <div className="space-y-2">
        <Held path="worktrees.cleanupAfterDays" value={cleanupWord(now)}>
          <CleanupAfterField
            wide
            value={now}
            disabled={acting}
            onChange={(days) => save('worktrees.cleanupAfterDays', days)}
          />
        </Held>
        <Muted size="xs">Checks once an hour while Mesa is open and tells you in the Inbox.</Muted>
      </div>
    </SettingRow>
  );
}
