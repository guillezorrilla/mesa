import type { AutomationRule, AutomationRun } from '@mesa/core';
// Advisor reviews are dispatched with the concrete project on each run.
export const ADVISED_PROJECTS = 'advised projects';
export function sameRule(rule: AutomationRule, ran: AutomationRule) {
  return (
    rule.name === ran.name &&
    (rule.project === ran.project ||
      (rule.project === ADVISED_PROJECTS && rule.bot === ran.bot && ran.when === 'pr'))
  );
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
  const reviews = rules.filter((r) => r.project === ADVISED_PROJECTS);
  for (const run of runs) {
    const active = reviews.find((r) => sameRule(r, run.rule));
    // Each wait of a bot runs once by a rule of its own: together they are one row.
    const waits = run.rule.when === 'once' && { ...run.rule, name: `Waits of ${run.rule.bot}` };
    row(active ?? (waits || run.rule), true).runs.push(run);
  }
  return [...rows.values()];
}
