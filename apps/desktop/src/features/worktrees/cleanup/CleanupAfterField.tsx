import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CleanupOnDialog } from './CleanupOnDialog';

const DAYS = [0, 7, 14, 30];

/** `Off`, or `7 days`. */
export const cleanupWord = (days: number) => (days ? `${days} days` : 'Off');

/**
 * Off, or the days after which Mesa removes a finished worktree, for the profile or one `project`.
 * Turning it on, or to fewer days, first shows what that removes now.
 */
export function CleanupAfterField(props: {
  value: number;
  project?: string;
  wide?: boolean;
  disabled: boolean;
  onChange: (days: number) => void;
}) {
  const { value: now, onChange } = props;
  const [asked, setAsked] = useState<number>();
  // One set in config.yaml or mesa.yaml to another number of days shows too.
  const choices = DAYS.includes(now) ? DAYS : [...DAYS, now].sort((a, b) => a - b);
  return (
    <>
      <SegmentedControl
        label="Remove finished worktrees by itself"
        wide={props.wide}
        value={now}
        disabled={props.disabled}
        options={choices.map((days) => [days, cleanupWord(days)] as const)}
        onChange={(days) =>
          days > 0 && (now === 0 || days < now) ? setAsked(days) : onChange(days)
        }
      />
      {asked !== undefined && (
        <CleanupOnDialog
          days={asked}
          project={props.project}
          busy={props.disabled}
          onConfirm={() => {
            onChange(asked);
            setAsked(undefined);
          }}
          onCancel={() => setAsked(undefined)}
        />
      )}
    </>
  );
}
