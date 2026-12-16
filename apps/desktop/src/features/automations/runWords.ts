import type { AutomationRun } from '@mesa/core';
import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleSlash,
  CircleX,
  LoaderCircle,
  type LucideIcon,
} from 'lucide-react';

/** A run's status as a person reads it: its word, its mark and the mark's colour. */
export const RUN_MARKS: Record<
  AutomationRun['status'],
  { label: string; icon: LucideIcon; ink: string }
> = {
  pending: { label: 'Waits for your OK', icon: CircleAlert, ink: 'text-state-waiting' },
  queued: { label: 'Starts soon', icon: CircleDashed, ink: 'text-muted-foreground' },
  running: {
    label: 'Running',
    icon: LoaderCircle,
    ink: 'text-state-working motion-safe:animate-spin',
  },
  done: { label: 'Done', icon: CircleCheck, ink: 'text-state-idle' },
  failed: { label: 'Failed', icon: CircleX, ink: 'text-state-failed' },
  cancelled: { label: 'Cancelled', icon: CircleSlash, ink: 'text-muted-foreground' },
  skipped: { label: 'Skipped', icon: CircleSlash, ink: 'text-muted-foreground' },
};

/** What started a run, in words: who did what, and `on`, the pull request or ticket it is about. */
export function startedBy({ rule, trigger }: AutomationRun): { what: string; on?: string } {
  const { author, event } = trigger;
  const on = trigger.pr ? `pull request #${trigger.pr}` : trigger.ticket;
  switch (trigger.kind) {
    case 'cron':
      return { what: 'On its schedule' };
    case 'file':
      return { what: `${rule.file ?? 'A file'} changed` };
    case 'state': {
      const sure = trigger.confidence;
      const how = sure === undefined ? '' : `, ${Math.round(sure * 100)}% sure`;
      return { what: `A session became ${rule.state}${how}` };
    }
    case 'ticket':
      return { what: 'New ticket', on: trigger.value };
    case 'asked':
      return { what: `${author ?? 'Someone'} asked ${rule.bot ?? 'the bot'} on`, on };
    case 'pr':
      if (event === 'opened') return { what: 'Opened:', on };
      if (event === 'check-failed') return { what: `${trigger.check ?? 'A check'} failed on`, on };
      if (event === 'checks-passed') return { what: 'Checks passed on', on };
      if (event === 'review-asked') return { what: 'Your review is asked on', on };
      if (event === 'review') return { what: `${author ?? 'Someone'} reviewed`, on };
      return { what: `${author ?? 'Someone'} commented on`, on };
  }
}
