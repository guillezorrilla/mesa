import type { AutomationRule } from '@mesa/core';
import { AGENT_NAMES, AGENT_STATES } from '@mesa/core/browser';
import { landed, type PrEvent, type When } from './triggers';

/** What a pull request rule can be limited by. */
export const LIMITS = ['author', 'label', 'into'] as const;

/** A rule that starts an agent of its own, not one that types to a session there is. */
export const runsAgent = (action: AutomationRule['run']) => action !== 'send' && action !== 'ask';

/** The rule the form's fields and the chosen trigger, event and action make. */
export function ruleOf(
  data: FormData,
  when: When,
  pr: PrEvent,
  action: AutomationRule['run'],
  schedule: string,
  changes: boolean,
  bot?: string,
): AutomationRule {
  const value = (name: string) => String(data.get(name) ?? '');
  const rule: AutomationRule = {
    name: value('name'),
    project: value('project'),
    enabled: true,
    when,
    run: action,
    guardrail: value('guardrail') === 'allow' ? 'allow' : 'ask',
  };
  if (when === 'cron') rule.cron = schedule;
  if (when === 'file') rule.file = value('file');
  if (when === 'state') rule.state = AGENT_STATES.find((s) => s === value('state'));
  if (when === 'pr') rule.pr = pr;
  if (when === 'pr' && landed(pr) && value('again'))
    rule.again = value('again').replaceAll(' ', '');
  if (when === 'pr' && pr !== 'released')
    for (const limit of LIMITS) if (value(limit).trim()) rule[limit] = value(limit).trim();
  if (when === 'ticket') {
    if (value('view')) rule.view = value('view');
    if (value('savedView')) rule.savedView = value('savedView');
    if (changes) rule.changes = schedule;
  }
  if (action === 'skill') {
    rule.skill = value('skill');
    rule.args = value('args').split('\n').filter(Boolean);
  }
  if (action === 'send') {
    rule.session = value('session');
    rule.prompt = value('prompt');
  }
  if (action === 'ask') {
    rule.bot = bot;
    rule.prompt = value('prompt');
  }
  if (action === 'open') rule.goal = value('goal');
  if (action === 'refresh') rule.notes = data.get('notes') === 'on';
  if (runsAgent(action)) rule.agent = AGENT_NAMES.find((agent) => agent === value('agent'));
  return rule;
}
