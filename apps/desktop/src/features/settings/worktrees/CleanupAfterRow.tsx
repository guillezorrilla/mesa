import { Clock } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { CleanupOnDialog } from '@/features/worktrees/cleanup/CleanupOnDialog';
import { Held } from '../Held';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';

const DAYS = [0, 7, 14, 30];

/**
 * `worktrees.cleanupAfterDays`: Off, or the days after which Mesa removes a finished worktree.
 * Turning it on, or to fewer days, first shows what that removes now.
 */
export function CleanupAfterRow() {
  const { config, acting, save } = useSettings();
  const now = config.worktrees.cleanupAfterDays;
  const [asked, setAsked] = useState<number>();
  const set = (days: number) => save('worktrees.cleanupAfterDays', days);
  // One set in config.yaml to another number of days shows too.
  const choices = DAYS.includes(now) ? DAYS : [...DAYS, now].sort((a, b) => a - b);
  return (
    <SettingRow
      icon={Clock}
      title="Remove finished worktrees by itself"
      description="Merged, no session, nothing uncommitted and idle that long. Pinned worktrees, and any opened in the last day, always stay."
      keywords="cleanup days idle automatic"
    >
      <div className="space-y-2">
        <Held path="worktrees.cleanupAfterDays" value={now ? `${now} days` : 'Off'}>
          <SegmentedControl
            label="Remove finished worktrees by itself"
            wide
            value={now}
            disabled={acting}
            options={choices.map((days) => [days, days ? `${days} days` : 'Off'] as const)}
            onChange={(days) =>
              days > 0 && (now === 0 || days < now) ? setAsked(days) : set(days)
            }
          />
        </Held>
        <Muted size="xs">Checks once an hour while Mesa is open and tells you in the Inbox.</Muted>
      </div>
      {asked !== undefined && (
        <CleanupOnDialog
          days={asked}
          busy={acting}
          onConfirm={() => {
            set(asked);
            setAsked(undefined);
          }}
          onCancel={() => setAsked(undefined)}
        />
      )}
    </SettingRow>
  );
}
