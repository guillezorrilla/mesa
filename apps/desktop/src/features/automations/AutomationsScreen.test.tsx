// @vitest-environment happy-dom
import type { AutomationRule } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { BotsContext, useBots } from '@/features/bots/useBots';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  PROJECTS,
  renderWithMesa,
  testBot,
  testBotDetail,
  toastTexts,
} from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import { AutomationsScreen } from './AutomationsScreen';

const button = (label: string, root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLButtonElement>('button')].find(
    (b) => b.textContent?.trim() === label || b.getAttribute('aria-label') === label,
  );
const byId = (id: string) => document.getElementById(id) ?? undefined;
const type = (id: string, value: string) =>
  act(async () => {
    const field = document.getElementById(id) as HTMLInputElement;
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), 'value')?.set?.call(field, value);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });

test('empty rules, form defaults, adding, toggling and confirmed removal use real client commands', async () => {
  let rules: AutomationRule[] = [];
  const { bridge, calls } = fakeBridge({
    'automations list': () => envelope(rules),
    projects: () => envelope(PROJECTS),
    'automations add': (args) => {
      const rule = JSON.parse(args.at(-1) ?? '');
      rules = [rule];
      return envelope(rule);
    },
    'automations plan': () =>
      envelope({ rule: rules[0], revision: 'rev', ask: true, target: 'pull request #7' }),
    'automations run': () => envelope({ id: 'test-run' }),
    'automations disable': () => {
      rules = rules.map((r) => ({ ...r, enabled: false }));
      return envelope(rules[0]);
    },
    'automations enable': () => {
      rules = rules.map((r) => ({ ...r, enabled: true }));
      return envelope(rules[0]);
    },
    'automations remove': () => {
      const rule = rules[0];
      rules = [];
      return envelope(rule);
    },
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  expect(byTestId('automations-screen')[0]?.textContent).toContain('No automations yet');
  await click(button('Add automation'));
  await type('automation-name', 'Refresh docs');
  expect(byTestId('automation-sentence')[0]?.textContent).toContain('Every day at 9:00 AM');
  await click(byTestId('change-schedule')[0]);
  await click(button('Interval'));
  await click(button('Apply schedule'));
  expect(byTestId('automation-sentence')[0]?.textContent).toContain('Every 15 minutes');
  await click(byTestId('change-schedule')[0]);
  await click(button('Cron'));
  await type('schedule-expression', '*/2 * * * *');
  await click(button('Apply schedule'));
  await click(byTestId('automation-add')[0]);
  expect(rules[0]).toMatchObject({
    name: 'Refresh docs',
    when: 'cron',
    cron: '*/2 * * * *',
    run: 'refresh',
    guardrail: 'ask',
    enabled: true,
    notes: false,
    agent: 'claude',
  });
  expect(byTestId('automation-rule-dialog')).toHaveLength(0);
  await click(button('Run now'));
  expect(calls.some((c) => c[2] === 'run')).toBe(false);
  expect(document.body.textContent).toContain('pull request #7');
  await click(byTestId('confirm-automation-run')[0]);
  expect(calls).toContainEqual([
    '--json',
    'automations',
    'run',
    '--revision',
    'rev',
    '--yes',
    '--',
    'Refresh docs',
  ]);
  await click(button('Disable Refresh docs'));
  expect(rules[0]?.enabled).toBe(false);
  await click(button('Enable Refresh docs'));
  expect(rules[0]?.enabled).toBe(true);
  await click(button('Remove'));
  expect(calls.some((c) => c[2] === 'remove')).toBe(false);
  await click(byTestId('automation-remove')[0]);
  expect(rules).toEqual([]);
  expect(calls).toContainEqual(['--json', 'automations', 'remove', '--', 'Refresh docs']);
  expect(calls.some((c) => c.includes('install'))).toBe(false);
});

test('Run now ignores monitor statistics on a listed rule', async () => {
  const rule: AutomationRule = {
    name: 'Monitor',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '0 9 * * *',
    run: 'ask',
    bot: 'Scout',
    prompt: 'Review builds',
    guardrail: 'allow',
    monitor: { source: 'Jenkins', response: 'report' },
  };
  const { bridge, calls } = fakeBridge({
    'automations list': () =>
      envelope([{ ...rule, monitorStats: { method: 'agent', dispatchedTurns: 3 } }]),
    'automations plan': () => envelope({ rule, revision: 'saved', ask: false, target: null }),
    'automations run': () => envelope({ id: 'test-run' }),
    projects: () => envelope(PROJECTS),
  });
  await renderWithMesa(<AutomationsScreen />, bridge);
  await click(button('Run now'));
  expect(calls).toContainEqual([
    '--json',
    'automations',
    'run',
    '--revision',
    'saved',
    '--',
    'Monitor',
  ]);
});

test('Run now refreshes a replaced Allow rule and waits for a new click', async () => {
  let rule: AutomationRule = {
    name: 'Review',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '0 9 * * *',
    run: 'open',
    goal: 'Review the tests',
    guardrail: 'allow',
  };
  const { bridge, calls } = fakeBridge({
    'automations list': () => envelope([rule]),
    'automations plan': () => envelope({ rule, revision: 'updated', ask: false, target: null }),
    'automations run': () => envelope({ id: 'test-run' }),
    projects: () => envelope(PROJECTS),
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  expect(document.body.textContent).toContain('Review the tests');
  rule = { ...rule, goal: 'Publish the changes' };
  await click(button('Run now'));
  expect(calls.some((c) => c[2] === 'run')).toBe(false);
  expect(toastTexts(byTestId)).toContain('This rule changed. Review it before running it.');
  expect(document.body.textContent).toContain('Publish the changes');
  await click(button('Run now'));
  expect(calls).toContainEqual([
    '--json',
    'automations',
    'run',
    '--revision',
    'updated',
    '--',
    'Review',
  ]);
});

test('trigger/action controls follow choices, and a failed save keeps fields and shows the error', async () => {
  const { bridge } = fakeBridge({
    'automations list': () => envelope([]),
    projects: () => envelope(PROJECTS),
    'automations add': () => failure('Invalid automation'),
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  await click(button('Add automation'));
  await type('automation-name', 'New rule');
  await click(byId('automation-when-file'));
  expect(document.getElementById('schedule-expression')).toBeNull();
  await type('automation-file', 'docs/spec.md');
  await click(button('Run a skill'));
  expect(document.getElementById('automation-skill')).not.toBeNull();
  await click(button('Send a prompt'));
  expect(document.getElementById('automation-prompt')).not.toBeNull();
  await click(button('Open a session'));
  expect(document.getElementById('automation-goal')).not.toBeNull();
  await click(button('Refresh items'));
  await click(byTestId('automation-add')[0]);
  expect(byTestId('automation-rule-dialog')).toHaveLength(1);
  expect((document.getElementById('automation-name') as HTMLInputElement).value).toBe('New rule');
  expect(toastTexts(byTestId)).toContain('Invalid automation');
  await click(byId('automation-when-state'));
  expect(document.getElementById('automation-state')).not.toBeNull();
});

test('a pull request rule takes one of four events and reads as its sentence', async () => {
  let added: AutomationRule | undefined;
  const { bridge } = fakeBridge({
    'automations list': () => envelope([]),
    projects: () => envelope(PROJECTS.map((p) => ({ ...p, exists: true }))),
    'automations add': (args) => {
      added = JSON.parse(args.at(-1) ?? '');
      return envelope(added);
    },
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  await click(button('Add automation'));
  await type('automation-name', 'ci-triage');
  await click(button('Open a session'));
  await type('automation-goal', 'Say if this failure is flaky or real');
  await click(byId('automation-when-pr'));
  for (const label of ['Opened', 'Check fails', 'Review', 'Comment'])
    expect(button(label)).toBeDefined();
  await click(byId('automation-pr-check-failed'));
  const project = document.getElementById('automation-project')?.textContent;
  expect(byTestId('automation-sentence')[0]?.textContent).toBe(
    `When a check fails on a pull request in ${project}, open a session with Claude Code, asks first`,
  );
  await type('automation-author', ' rosa ');
  expect(byTestId('automation-sentence')[0]?.textContent).toContain('(by rosa)');
  await click(byTestId('automation-add')[0]);
  expect(added).toMatchObject({
    author: 'rosa',
    name: 'ci-triage',
    project,
    when: 'pr',
    pr: 'check-failed',
    run: 'open',
    goal: 'Say if this failure is flaky or real',
    guardrail: 'ask',
  });
  expect(added).not.toHaveProperty('cron');
  expect(added).not.toHaveProperty('label');
});

test("a ticket rule picks one of the project's followed views and reads as its sentence", async () => {
  let added: AutomationRule | undefined;
  const projects = PROJECTS.map((p) => ({ ...p, exists: true }));
  const project = projects[0]?.name ?? '';
  const view = (name: string, following: string[]) => ({
    name,
    provider: 'github',
    repo: 'acme/lantern-cove',
    describe: 'GitHub acme/lantern-cove',
    following,
  });
  const { bridge } = fakeBridge({
    'automations list': () => envelope([]),
    projects: () => envelope(projects),
    'tickets views': () => envelope([view('Sprint', [project]), view('Elsewhere', ['tide-pool'])]),
    'automations add': (args) => {
      added = JSON.parse(args.at(-1) ?? '');
      return envelope(added);
    },
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  await click(button('Add automation'));
  await type('automation-name', 'triage');
  await click(button('Open a session'));
  await type('automation-goal', 'Check it has steps to reproduce and look for duplicates');
  await click(byId('automation-when-ticket'));
  const picker = document.getElementById('automation-view') as HTMLSelectElement;
  expect([...picker.options].map((o) => o.text)).toEqual(['Any followed view', 'Sprint']);
  await act(async () => {
    picker.value = 'Sprint';
    picker.dispatchEvent(new Event('change', { bubbles: true }));
  });
  expect(byTestId('automation-sentence')[0]?.textContent).toBe(
    `When a new ticket appears in ${project}'s Sprint view, open a session with Claude Code, asks first`,
  );
  await click(byTestId('automation-add')[0]);
  expect(added).toMatchObject({
    name: 'triage',
    project,
    when: 'ticket',
    view: 'Sprint',
    run: 'open',
  });
});

test('install, saved approvals, failure history and uninstall use explicit client commands', async () => {
  let installed = false;
  let pending = true;
  const id = '01ARZ3NDEKTSV4RRFFQ69G5FAV';
  const rule = {
    name: 'Refresh docs',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '*/2 * * * *',
    run: 'refresh',
    guardrail: 'ask',
  };
  const status = () =>
    envelope({
      installed,
      loaded: installed,
      runs: [
        {
          id,
          rule,
          trigger: { kind: 'cron', at: '2026-10-02T12:00:00Z' },
          status: pending ? 'pending' : 'queued',
          approved: !pending,
        },
        {
          id: `${id.slice(0, -1)}W`,
          rule,
          trigger: { kind: 'cron', at: '2026-10-02T10:00:00Z' },
          status: 'failed',
          reason: 'Source needs reconnect',
          approved: false,
        },
      ],
    });
  const { bridge, calls } = fakeBridge({
    'automations list': () => envelope([rule]),
    'automations status': status,
    'automations install': () => {
      installed = true;
      return status();
    },
    'automations uninstall': () => {
      installed = false;
      return status();
    },
    'automations approve': () => {
      pending = false;
      return envelope({ id, status: 'queued' });
    },
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  expect(calls.some((c) => c.includes('install'))).toBe(false);
  await click(button('Install scheduler'));
  expect(byTestId('automations-screen')[0]?.textContent).toContain('Background runs on');
  expect(byTestId('automations-screen')[0]?.textContent).toContain('Source needs reconnect');
  await click(button('Approve Refresh docs'));
  expect(calls).toContainEqual(['--json', 'automations', 'approve', '--', id]);
  expect(byTestId('automations-screen')[0]?.textContent).toContain('Queued');
  await click(button('Background runs on'));
  await click(button('Uninstall scheduler'));
  expect(installed).toBe(false);
});

test('Edit opens the form on the rule and saves it whole, still off', async () => {
  const rule = {
    name: 'Triage',
    project: 'tide',
    enabled: false,
    when: 'ticket',
    view: 'Sprint',
    run: 'open',
    goal: 'Look for duplicates',
    agent: 'codex',
    guardrail: 'allow',
  };
  const { bridge, calls } = fakeBridge({
    'automations list': () => envelope([rule]),
    'automations status': () => envelope({ installed: false, loaded: false, runs: [] }),
    'automations edit': () => envelope(rule),
    'tickets views': () => envelope([]),
    projects: () => envelope(PROJECTS.map((p) => ({ ...p, exists: true }))),
  });
  const byTestId = await renderWithMesa(<AutomationsScreen />, bridge);
  await click(button('Edit Triage'));
  expect(byTestId('automation-save')[0]?.textContent).toBe('Save rule');
  await type('automation-name', 'Triage tickets');
  await click(byTestId('automation-save')[0]);
  const edited = calls.find((args) => args.includes('edit')) ?? [];
  expect(edited.slice(0, -1)).toEqual(['--json', 'automations', 'edit', '--', 'Triage']);
  expect(JSON.parse(edited.at(-1) ?? '')).toEqual({ ...rule, name: 'Triage tickets' });
  expect(calls.some((args) => args.includes('install'))).toBe(false);
});

test('a run says what started it and links to it, and a finished one opens its session', async () => {
  const rule = {
    name: 'Answer comments',
    project: 'lantern-cove',
    enabled: true,
    when: 'pr',
    pr: 'comment',
    run: 'open',
    goal: 'Read it',
    guardrail: 'ask',
  };
  const url = 'https://github.com/acme/lantern-cove/pull/7#c1';
  const { bridge } = fakeBridge({
    'automations list': () => envelope([rule]),
    'automations status': () =>
      envelope({
        installed: true,
        loaded: true,
        runs: [
          {
            id: '01ARZ3NDEKTSV4RRFFQ69G5FAV',
            rule,
            trigger: {
              kind: 'pr',
              at: '2026-10-02T12:00:00Z',
              value: 'comment:7:c1',
              event: 'comment',
              pr: 7,
              url,
              author: 'harbor',
              excerpt: 'Add the low tide',
            },
            status: 'done',
            approved: true,
            result: { session: 'aaaaaaaa' },
          },
        ],
      }),
  });
  const navigate = vi.fn();
  const byTestId = await renderWithMesa(
    <NavigateContext value={navigate}>
      <AutomationsScreen />
    </NavigateContext>,
    bridge,
  );
  const row = byTestId('automation-run')[0];
  expect(row?.textContent).toContain('harbor commented on pull request #7');
  expect(row?.textContent).toContain('Add the low tide');
  expect(row?.textContent).not.toContain('2026-10-02T');
  expect(row?.querySelector('a')?.getAttribute('href')).toBe(url);
  await click(button('Open the session of Answer comments'));
  expect(navigate).toHaveBeenCalledWith({ kind: 'session', id: 'aaaaaaaa' });
});

test('a project tab lists only its rules as sentences, warns while the scheduler is not installed and preselects the project', async () => {
  let installed = false;
  const rule = (name: string, project: string): AutomationRule => ({
    name,
    project,
    enabled: true,
    when: 'cron',
    cron: '0 9 * * 1-5',
    run: 'skill',
    skill: 'standup',
    guardrail: 'ask',
  });
  const { bridge, calls } = fakeBridge({
    'automations list': () => envelope([rule('Standup', 'tide'), rule('Other', 'lantern-cove')]),
    'automations status': () =>
      envelope({
        installed,
        loaded: installed,
        runs: [
          {
            id: '01ARZ3NDEKTSV4RRFFQ69G5FAV',
            rule: rule('Standup', 'tide'),
            trigger: { kind: 'cron', at: '2026-10-02T09:00:00Z' },
            status: 'failed',
            reason: 'Skill missing',
            approved: false,
          },
        ],
      }),
    'automations install': () => {
      installed = true;
      return envelope({ installed, loaded: installed, runs: [] });
    },
    projects: () => envelope(PROJECTS.map((p) => ({ ...p, exists: true }))),
  });
  const byTestId = await renderWithMesa(<AutomationsScreen opened={{ project: 'tide' }} />, bridge);
  const text = () => document.body.textContent ?? '';
  expect(text()).toContain('Weekdays at 9:00 AM, run skill standup, asks first');
  expect(text()).toContain('Failed');
  expect(text()).toContain('Skill missing');
  expect(text()).not.toContain('Other');
  expect(byTestId('scheduler-step')[0]?.textContent).toContain('First, install the scheduler');
  expect(text()).toContain('Scheduler not installed');
  await click(button('Install scheduler'));
  expect(calls).toContainEqual(['--json', 'automations', 'install']);
  expect(byTestId('scheduler-step')).toHaveLength(0);
  await click(button('Add automation'));
  expect(document.getElementById('automation-project')?.textContent).toBe('tide');
});

test('split view keeps approvals and past rules reachable within the project filter', async () => {
  const rule = (name: string, project = 'tide'): AutomationRule => ({
    name,
    project,
    enabled: true,
    when: 'cron',
    cron: '0 9 * * *',
    run: 'refresh',
    guardrail: 'ask',
  });
  const saved = rule('Old rule');
  const { bridge, calls } = fakeBridge({
    'automations list': () =>
      envelope([
        rule('Briefing'),
        { ...rule('Weekly'), enabled: false },
        rule('Elsewhere', 'atlas'),
      ]),
    'automations status': () =>
      envelope({
        installed: true,
        loaded: true,
        runs: [
          {
            id: '01ARZ3NDEKTSV4RRFFQ69G5FAV',
            rule: saved,
            trigger: { kind: 'cron', at: '2026-10-02T12:00:00Z', value: '9' },
            status: 'pending',
          },
        ],
      }),
    'automations cancel': () => envelope({ status: 'cancelled' }),
  });
  await renderWithMesa(<AutomationsScreen opened={{ project: 'tide' }} />, bridge);
  expect(button('View Elsewhere')).toBeUndefined();
  expect(button('View Briefing')).toBeDefined();
  await click(button('View Old rule'));
  expect(button('Remove')).toBeUndefined();
  await click(button('Cancel Old rule'));
  expect(calls).toContainEqual([
    '--json',
    'automations',
    'cancel',
    '--',
    '01ARZ3NDEKTSV4RRFFQ69G5FAV',
  ]);
  await click(button('All rules'));
  await click(button('Off 1'));
  expect(button('View Weekly')).toBeDefined();
  expect(button('View Briefing')).toBeUndefined();
  await click(button('Needs you 1'));
  expect(button('View Old rule')).toBeDefined();
});

test('a paused bot opens its schedule without starting chat and resumes only after confirmation', async () => {
  const at = '2026-10-02T12:00:00Z';
  let bot = testBot('scout', { paused: { at } });
  const rule = {
    name: 'Weekly',
    project: 'tide',
    when: 'cron',
    cron: '0 9 * * 1',
    run: 'ask',
    enabled: true,
    bot: bot.name,
    preset: 'weekly',
    guardrail: 'allow',
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'automations add': () => failure('Choose a different name'),
    'bots list': () => envelope([bot]),
    'bots show': () => envelope(testBotDetail(bot)),
    'bots resume': () => {
      bot = testBot('scout');
      return envelope({ items: [{ name: 'scout', ok: true, result: {} }] });
    },
    'automations list': () => envelope([rule]),
    'automations status': () =>
      envelope({
        installed: true,
        loaded: true,
        runs: [
          {
            id: '01ARZ3NDEKTSV4RRFFQ69G5FAV',
            rule,
            trigger: { kind: 'cron', at, value: '9' },
            status: 'queued',
            reason: bot.paused
              ? 'scout is paused: nothing reaches it until mesa bots resume scout'
              : undefined,
          },
          {
            id: '01ARZ3NDEKTSV4RRFFQ69G5FAW',
            rule,
            trigger: { kind: 'cron', at: '2026-10-03T12:00:00Z', value: '10' },
            status: 'cancelled',
          },
        ],
      }),
  });
  function Screen() {
    const value = useBots({ sessions: [], navigateLatest: vi.fn() });
    return (
      <BotsContext value={value}>
        <AutomationsScreen />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  expect(button('View Weekly')?.textContent).toContain('Held');
  expect(button('Needs you 1')).toBeDefined();
  expect(button('Remove')).toBeUndefined();
  expect(button('Cancel Weekly')).toBeDefined();
  expect(document.body.textContent).not.toContain('mesa bots resume');
  await click(button("Open Scout's schedule"));
  expect(byTestId('bot-schedule')[0]?.textContent).toContain('Heartbeat');
  expect(calls.some((c) => c[2] === 'chat')).toBe(false);
  await click(button('Add', byTestId('bot-schedule')[0]));
  await type('automation-name', 'New rule');
  await type('automation-prompt', 'Check recent tickets');
  await click(byTestId('automation-add')[0]);
  expect(calls.some((c) => c[2] === 'add')).toBe(true);
  expect(byTestId('bot-schedule')).toHaveLength(1);
  expect(byTestId('automation-rule-dialog')).toHaveLength(1);
  await type('automation-name', '');
  await type('automation-prompt', '');
  await click(button('Cancel', byTestId('automation-rule-dialog')[0]));
  await click(byTestId('close-schedule')[0]);
  await click(button('Resume Scout'));
  await click(button('Cancel', byTestId('resume-automation-bot')[0]));
  expect(byTestId('resume-automation-bot')).toHaveLength(0);
  expect(calls.some((c) => c[2] === 'resume')).toBe(false);
  await click(button('Resume Scout'));
  await click(byTestId('resume-bot')[0]);
  expect(calls).toContainEqual(['--json', 'bots', 'resume', '--', 'scout']);
  expect(byTestId('automation-run')[0]?.textContent).toContain('Queued');
  expect(button('Resume Scout')).toBeUndefined();
});
