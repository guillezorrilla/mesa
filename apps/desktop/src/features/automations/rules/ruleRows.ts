import type { AutomationRule, AutomationRun } from '@mesa/core';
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
