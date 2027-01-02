import { expect, test } from 'vitest';
import { describeAutomation } from './describe.js';
import { type AutomationRule, AutomationRuleSchema } from './schema.js';

const base = { name: 'r', project: 'lantern-cove', enabled: true } as const;

test('a rule reads as its trigger, action and guardrail', () => {
  expect(
    describeAutomation({
      ...base,
      when: 'cron',
      cron: '0 9 * * 1-5',
      run: 'skill',
      skill: 'standup',
      guardrail: 'ask',
    }),
  ).toBe('Weekdays at 9:00 AM, run skill standup, asks first');
  expect(
    describeAutomation({
      ...base,
      when: 'file',
      file: 'docs/plan.md',
      run: 'open',
      goal: 'Review the plan',
      agent: 'codex',
      guardrail: 'allow',
    }),
  ).toBe('When docs/plan.md changes, open a session with Codex, runs without asking');
  expect(
    describeAutomation({
      ...base,
      when: 'state',
      state: 'done',
      run: 'send',
      session: 'lantern-cove-1',
      prompt: 'next',
      guardrail: 'ask',
    }),
  ).toBe('When a session becomes done, message session lantern-cove-1, asks first');
});

test('a rule of a bot names the bot it asks', () => {
  const rule = AutomationRuleSchema.parse({
    ...base,
    when: 'cron',
    cron: '0 9 * * *',
    run: 'ask',
    bot: 'scout',
    prompt: 'Read the tides',
    guardrail: 'allow',
  });
  expect(describeAutomation(rule)).toBe('Every day at 9:00 AM, ask scout, runs without asking');
  expect(AutomationRuleSchema.safeParse({ ...rule, bot: undefined }).success).toBe(false);
  expect(AutomationRuleSchema.safeParse({ ...rule, run: 'send' }).success).toBe(false);
});

test('a pull request rule reads as its event in its project', () => {
  const rule = (pr: NonNullable<AutomationRule['pr']>) =>
    describeAutomation({ ...base, when: 'pr', pr, run: 'open', goal: 'g', guardrail: 'ask' });
  expect(rule('check-failed')).toBe(
    'When a check fails on a pull request in lantern-cove, open a session, asks first',
  );
  expect(rule('opened')).toBe(
    'When a pull request opens in lantern-cove, open a session, asks first',
  );
  expect(rule('review')).toBe(
    'When a pull request in lantern-cove gets a review, open a session, asks first',
  );
  expect(rule('checks-passed')).toBe(
    'When the checks of a pull request in lantern-cove pass, open a session, asks first',
  );
  expect(rule('review-asked')).toBe(
    'When a pull request in lantern-cove asks for your review, open a session, asks first',
  );
  expect(rule('comment')).toBe(
    'When a pull request in lantern-cove gets a comment, open a session, asks first',
  );
  expect(rule('merged')).toBe(
    'When a pull request merges in lantern-cove, open a session, asks first',
  );
  expect(rule('conflicted')).toBe(
    'When a pull request in lantern-cove gets conflicts, open a session, asks first',
  );
  const limited = { author: 'rosa', label: 'urgent', into: 'main' };
  const opened = { ...base, when: 'pr', pr: 'opened', run: 'refresh', guardrail: 'ask' } as const;
  expect(describeAutomation({ ...opened, ...limited })).toBe(
    'When a pull request opens in lantern-cove (by rosa, labelled urgent, into main), refresh sources, asks first',
  );
  expect(AutomationRuleSchema.safeParse({ ...opened, ...limited }).success).toBe(true);
  expect(AutomationRuleSchema.safeParse({ ...opened, pr: 'released', into: 'main' }).success).toBe(
    false,
  );
  const again = { ...base, when: 'pr', run: 'open', goal: 'g', guardrail: 'ask' } as const;
  expect(describeAutomation({ ...again, pr: 'released', again: '2,8,24' })).toBe(
    'When lantern-cove has a new release or tag, and again 2, 8 and 24 hours later, open a session, asks first',
  );
  expect(AutomationRuleSchema.safeParse({ ...again, pr: 'opened', again: '2' }).success).toBe(
    false,
  );
});

test('a ticket rule reads as its view in its project, or every followed view', () => {
  const rule = (view?: string) =>
    describeAutomation({ ...base, when: 'ticket', view, run: 'open', goal: 'g', guardrail: 'ask' });
  expect(rule('Sprint')).toBe(
    "When a new ticket appears in lantern-cove's Sprint view, open a session, asks first",
  );
  expect(rule()).toBe(
    "When a new ticket appears in lantern-cove's followed views, open a session, asks first",
  );
});

test('common cron shapes read as words, any other as the expression', () => {
  const when = (cron: string) =>
    describeAutomation({ ...base, when: 'cron', cron, run: 'refresh', guardrail: 'ask' }).replace(
      ', refresh sources, asks first',
      '',
    );
  expect(when('* * * * *')).toBe('Every minute');
  expect(when('*/15 * * * *')).toBe('Every 15 minutes');
  expect(when('30 * * * *')).toBe('Every hour at :30');
  expect(when('0 */6 * * *')).toBe('Every 6 hours');
  expect(when('5 18 * * *')).toBe('Every day at 6:05 PM');
  expect(when('0 10 * * 0,6')).toBe('Weekends at 10:00 AM');
  expect(when('0 8 * * 1')).toBe('Mondays at 8:00 AM');
  expect(when('0 9 1 * *')).toBe('On the first of every month at 9:00 AM');
  expect(when('0 8 1 2 *')).toBe('On cron 0 8 1 2 *');
});
