import type { AutomationRule, AutomationRun } from '@mesa/core';
import { cronWords } from '@mesa/core/browser';
import { PR_EVENTS } from './triggers';

export function whenLabel(rule: AutomationRule) {
  switch (rule.when) {
    case 'cron':
      return cronWords(rule.cron ?? '');
    case 'file':
      return `${rule.file} changes`;
    case 'state':
      return `Session becomes ${rule.state}`;
    case 'ticket':
      return rule.view ? `New ticket in ${rule.view}` : 'New ticket';
    case 'asked':
      return 'Bot asked';
    case 'pr':
      return `PR: ${PR_EVENTS.find(([event]) => event === rule.pr)?.[1] ?? 'Event'}`;
  }
}

export type RuleRow = {
  key: string;
  rule: AutomationRule;
  runs: AutomationRun[];
  archived: boolean;
};

// Runs keep the rule as it was at dispatch, including after a rename or removal.
export function ruleRows(rules: AutomationRule[], runs: AutomationRun[]) {
  const rows = new Map<string, RuleRow>();
  function row(rule: AutomationRule, archived: boolean) {
    const key = JSON.stringify([rule.project, rule.name]);
    const existing = rows.get(key);
    if (existing) return existing;
    const entry: RuleRow = { key, rule, runs: [], archived };
    rows.set(key, entry);
    return entry;
  }
  for (const rule of rules) row(rule, false);
  for (const run of runs) row(run.rule, true).runs.push(run);
  return [...rows.values()];
}
