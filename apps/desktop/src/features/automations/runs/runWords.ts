import type { AutomationRun } from '@mesa/core';
import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CirclePause,
  CircleSlash,
  CircleX,
  LoaderCircle,
  type LucideIcon,
} from 'lucide-react';
import type { Bots } from '@/features/bots/useBots';

/** A run's status as a person reads it: its word, its mark and the mark's colour. */
const RUN_MARKS: Record<AutomationRun['status'], { label: string; icon: LucideIcon; ink: string }> =
  {
    pending: { label: 'Approval needed', icon: CircleAlert, ink: 'text-state-waiting' },
    queued: { label: 'Queued', icon: CircleDashed, ink: 'text-muted-foreground' },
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

export function heldBy(run: AutomationRun, bots: Bots | undefined) {
  const name = run.rule.bot;
  return run.status === 'queued' && name && bots?.named(name)?.paused ? name : undefined;
}

export function attentionRun(runs: AutomationRun[], bots: Bots | undefined) {
  const last = runs.at(-1);
  return (
    runs.find((run) => heldBy(run, bots)) ??
    runs.find((run) => run.status === 'pending') ??
    (last?.status === 'failed' ? last : undefined)
  );
}

export function runMark(run: AutomationRun, bots: Bots | undefined) {
  return heldBy(run, bots)
    ? { label: 'Held', icon: CirclePause, ink: 'text-state-waiting' }
    : RUN_MARKS[run.status];
}

/** How a bot's wait ended, by its trigger's `value`. */
const WAIT_ENDS: Record<string, string> = {
  time: 'The time it waited for came',
  checks: 'The checks finished on',
  review: 'A review came on',
  comment: 'A comment came on',
  merged: 'Merged:',
  closed: 'Closed without a merge:',
  expired: 'Its wait expired on',
  cancelled: 'Its wait was cancelled',
};

/** What started a run, in words: who did what, and `on`, the pull request or ticket it is about. */
export function startedBy({ rule, trigger, via }: AutomationRun): { what: string; on?: string } {
  const { author, event } = trigger;
  const on = trigger.pr ? `pull request #${trigger.pr}` : (trigger.tag ?? trigger.ticket);
  switch (trigger.kind) {
    case 'manual':
      return { what: via === 'phone' ? 'Run from the phone' : 'Run manually' };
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
      return { what: rule.changes ? 'Changed tickets' : 'New ticket', on: trigger.value };
    case 'once':
      return { what: WAIT_ENDS[trigger.value] ?? 'Its wait ended', on };
    case 'asked':
      return { what: `${author ?? 'Someone'} asked ${rule.bot ?? 'the bot'} on`, on };
    case 'pr':
      if (event === 'opened') return { what: 'Opened:', on };
      if (event === 'check-failed') return { what: `${trigger.check ?? 'A check'} failed on`, on };
      if (event === 'checks-passed') return { what: 'Checks passed on', on };
      if (trigger.look) return { what: `Look ${trigger.look} at`, on };
      if (event === 'conflicted') return { what: 'Conflicts on', on };
      if (event === 'merged') return { what: 'Merged:', on };
      if (event === 'released') return { what: 'Released:', on };
      if (event === 'review-asked') return { what: 'Your review is asked on', on };
      if (event === 'review') return { what: `${author ?? 'Someone'} reviewed`, on };
      return { what: `${author ?? 'Someone'} commented on`, on };
  }
}
