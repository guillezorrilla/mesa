import type { AutomationRule } from '@mesa/core';
import { cronWords } from '@mesa/core/browser';
import { PR_EVENTS, TRIGGERS } from '@/features/automations/rules/triggers';

/** What starts a rule, in the few words its row has room for; its sentence has the rest. */
export function startWords(
  rule: Pick<
    AutomationRule,
    'when' | 'cron' | 'pr' | 'state' | 'file' | 'view' | 'savedView' | 'changes'
  >,
) {
  const { when } = rule;
  if (when === 'cron') return cronWords(rule.cron ?? '');
  if (when === 'asked') return 'When it is asked';
  if (when === 'once') return 'Once';
  if (when === 'state') return `Session ${rule.state}`;
  if (when === 'file' && rule.file) return `${rule.file} changes`;
  if (rule.changes) return `${cronWords(rule.changes)} if tickets changed`;
  if (rule.savedView) return `New ticket in ${rule.savedView}`;
  if (when === 'ticket' && rule.view) return `New ticket in ${rule.view}`;
  const event = PR_EVENTS.find(([pr]) => when === 'pr' && pr === rule.pr)?.[1];
  const label = TRIGGERS.find(([each]) => each === when)?.[1] ?? when;
  return event ? `${label}: ${event.toLowerCase()}` : label;
}
