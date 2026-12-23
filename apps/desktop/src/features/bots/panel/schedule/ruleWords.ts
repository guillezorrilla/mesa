import type { AutomationRule } from '@mesa/core';
import { cronWords } from '@mesa/core/browser';
import { PR_EVENTS, TRIGGERS } from '@/features/automations/rules/triggers';

/** What starts a rule, in the few words its row has room for; its sentence has the rest. */
export function startWords(rule: Pick<AutomationRule, 'when' | 'cron' | 'pr' | 'state'>) {
  const { when } = rule;
  if (when === 'cron') return cronWords(rule.cron ?? '');
  if (when === 'asked') return 'When it is asked';
  if (when === 'state') return `Session ${rule.state}`;
  const event = PR_EVENTS.find(([pr]) => when === 'pr' && pr === rule.pr)?.[1];
  const label = TRIGGERS.find(([each]) => each === when)?.[1] ?? when;
  return event ? `${label}: ${event.toLowerCase()}` : label;
}
