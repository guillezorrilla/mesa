// @vitest-environment happy-dom
import type { AuditStatus, Config, ProjectRow } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import { SessionComposer } from '@/features/projects/overview/SessionComposer';
import { useOverviewState } from '@/features/projects/overview/useOverviewState';
import type { SettingsCategory } from '@/features/settings/categories';
import { renderSettings } from '@/features/settings/settingsFixture';
import {
  appearanceConfig,
  click,
  envelope,
  failure,
  fakeBridge,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { type Company, namesSessions } from './company';
import { ManagedBar } from './ManagedBar';
import { managedName, managedValue } from './managedWords';

const own = () => appearanceConfig({})().data as Config;

const BUCKET = {
  kind: 's3',
  endpoint: 'https://s3.eu-west-1.amazonaws.com',
  bucket: 'larkfield-shares',
  region: 'eu-west-1',
  prefix: 'mesa-shares/',
} as const;

function managed(): Config {
  const config = own();
  return {
    ...config,
    agents: { ...config.agents, claude: { skipPermissions: false } },
    sharing: { ...config.sharing, enabled: true, store: 'own', bucket: BUCKET },
    managed: [
      'agents.allowed',
      'agents.claude.skipPermissions',
      'org.name',
      'sharing.bucket',
      'sharing.store',
    ],
    managedOnly: { org: { name: 'Larkfield' }, agents: { allowed: ['claude', 'codex'] } },
  } as Config;
}

const STATUS: AuditStatus = {
  sink: { kind: 'https', to: 'https://log.larkfield.example' },
  managed: true,
  lastSent: new Date(Date.now() - 12 * 60_000).toISOString(),
  pending: 0,
  lastError: null,
  person: 'robin@larkfield.example',
  profiles: ['work'],
  sends: true,
  scheduler: true,
};

async function settings(
  category: SettingsCategory,
  config: Config = managed(),
  status: Partial<AuditStatus> = {},
) {
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'audit status': () => envelope({ ...STATUS, ...status }),
    'share list': () => envelope([]),
    'share store show': () =>
      envelope({
        store: 'own',
        bucket: BUCKET,
        key: false,
        maxDays: 7,
        corsRule: null,
        setup: { provider: 'aws', make: 'key' },
      }),
    'share store guide': () => failure('Not in this test.'),
  });
  const byTestId = await renderSettings(bridge, { category });
  return { byTestId, calls };
}

const words = () => document.body.textContent ?? '';

test('a flag the company turned off reads Off with a named lock, and opens its page', async () => {
  const { byTestId } = await settings('agents');
  const held = byTestId('set-by')[0];
  expect(held?.querySelector('output')?.textContent).toBe('Off');
  expect(held?.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe('Locked');
  const by = held?.querySelector('button');
  expect(by?.textContent).toBe('Set by Larkfield');
  await click(by as HTMLElement);
  const list = byTestId('managed-list')[0]?.textContent;
  expect(list).toContain('Claude Code: skip permissionsOff');
  expect(list).toContain('Agents you can startClaude Code and Codex');
  expect(list).toContain("Larkfield's storage");
  expect(list).not.toContain('Org');
  expect(words()).toContain('4 settings.');
  expect(words()).toContain('robin@larkfield.example');
  expect(byTestId('audit-state')[0]?.textContent).toBe('Sent 12m ago');
});

test('bots, Slack, logs, phone, connections and headless runs have a plain name and value', () => {
  const values: Record<string, unknown> = {
    'bots.enabled': false,
    'slack.enabled': true,
    'logs.mask': true,
    'logs.gcp': { projects: ['tide-prod'], envs: {} },
    'logs.fixProjects': { 'tide-prod/api': 'cove' },
    'phone.pairing': false,
    'phone.push': 'away',
    'sources.allowed': ['github', 'web'],
    'run.permissionMode': 'acceptEdits',
    'run.allowedTools': [],
  };
  const company = { value: (key: string) => values[key] } as unknown as Company;
  expect(
    Object.keys(values).map((key) => `${managedName(key)}: ${managedValue(company, key)}`),
  ).toEqual([
    'Bots: Off',
    'Slack: On',
    'Logs: hide emails and IP addresses from agents: On',
    'Logs: Google Cloud projects: tide-prod',
    'Logs: where a fix starts: cove',
    'Pairing a phone: Off',
    'Phone: notifications: When away',
    'Connections you can use: GitHub and Public web pages',
    'Headless runs: permission mode: Accept edits',
    'Headless runs: allowed tools: None',
  ]);
});

test('naming sessions is locked by its own rule, and by one that leaves nobody to ask', async () => {
  const config = managed();
  const larkfield = { org: { name: 'Larkfield' } };
  const rules: Partial<Config>[] = [
    { managed: ['sessions.autoName'], sessions: { ...config.sessions, autoName: false } },
    { managed: ['headless.enabled'], managedOnly: { ...larkfield, headless: { enabled: false } } },
    { managed: ['agents.allowed'], managedOnly: { ...larkfield, agents: { allowed: [] } } },
  ] as Partial<Config>[];
  for (const rule of rules) {
    const ruled = { ...config, ...rule } as Config;
    expect(namesSessions(ruled)).toBe(false);
    await settings('sessions', ruled);
    const row = [...document.querySelectorAll('#sessions-auto-name')]
      .at(-1)
      ?.closest('[data-setting-row]');
    expect(row?.querySelector('[data-testid="set-by"]')?.textContent).toBe('OffSet by Larkfield');
  }
  expect(
    namesSessions({
      ...config,
      managed: ['agents.allowed'],
      managedOnly: { ...larkfield, agents: { allowed: ['codex'] } },
    } as Config),
  ).toBe(true);
  expect(namesSessions(own())).toBe(true);
});

test('a record that is not sent says what waits, why, and that nobody has to act', async () => {
  const { byTestId } = await settings('organization', managed(), {
    pending: 3,
    lastError: 'the collector answered 503',
    lastSent: null,
  });
  expect(byTestId('audit-state')[0]?.textContent).toBe('Not sent yet');
  expect(words()).toContain('You do not have to do anything');
  expect(words()).toContain('3 records wait.');
  expect(words()).toContain('the collector answered 503');
});

test('records of moved projects are sent only on a yes of their own', async () => {
  const { byTestId, calls } = await settings('organization', managed(), { held: 3 });
  expect(words()).toContain('3 older records came with projects from another profile.');
  await click(byTestId('held-send')[0]);
  const sent = () => calls.filter((args) => args[2] === 'include');
  expect(sent()).toEqual([]);
  await click(byTestId('held-yes')[0]);
  expect(sent()).toEqual([['--json', 'audit', 'include', '--yes']]);
});

test('another profile than the ones collected says so', async () => {
  const { byTestId } = await settings('organization', managed(), { sends: false });
  expect(byTestId('audit-state')[0]?.textContent).toBe('Not from this profile');
});

test("the company's bucket asks for a key alone", async () => {
  const { byTestId, calls } = await settings('sharing');
  expect(words()).toContain("Larkfield's storage");
  expect(document.querySelector('[data-testid="share-store"]')).toBeNull();
  await click(byTestId('company-key')[0] as HTMLElement);
  await click(byTestId('bucket-next')[0] as HTMLElement);
  await act(async () => {});
  const guide = calls.find((args) => args[3] === 'guide');
  expect(guide).toEqual(expect.arrayContaining(['--only=key', '--bucket=larkfield-shares']));
});

function Composer({ agent }: { agent: string }) {
  const project = { ...PROJECTS[0], agent } as ProjectRow;
  const state = useOverviewState();
  return <SessionComposer project={project} state={state} busy={false} onStart={() => {}} />;
}

test('an agent the company does not allow cannot be started, and says which can', async () => {
  const { bridge } = fakeBridge({ config: () => envelope(managed()) });
  const byTestId = await renderWithMesa(<Composer agent="antigravity" />, bridge);
  expect(byTestId('agent-refused')[0]?.textContent).toBe(
    'Larkfield does not allow Antigravity CLI. You can start Claude Code or Codex.',
  );
  expect(document.querySelector<HTMLButtonElement>('button[type="submit"]')?.disabled).toBe(true);
  const allowed = await renderWithMesa(<Composer agent="codex" />, bridge);
  expect(allowed('agent-refused')).toEqual([]);
});

test('without a company nothing is locked, and Organization has only the guide', async () => {
  const { byTestId, calls } = await settings('organization', own());
  expect(byTestId('set-by')).toEqual([]);
  expect(words()).toContain('Set up Mesa for a company');
  expect(byTestId('managed-list')).toEqual([]);
  expect(calls.filter((args) => args[1] === 'audit')).toEqual([]);
});

test('a setup that was begun says whose it is and what is left, and a finished one that it is', async () => {
  const guide = async (states: string[]) => {
    const steps = states.map((state, at) => ({ id: `s${at}`, title: `Step ${at + 1}`, state }));
    const { bridge } = fakeBridge({
      config: () => envelope(own()),
      company: () => envelope({ begun: true, name: 'Larkfield', steps }),
    });
    const byTestId = await renderSettings(bridge, { category: 'organization' });
    const open = byTestId('company-guide-open')[0];
    return [open?.closest('[data-setting-row]')?.textContent, open?.textContent];
  };
  const [some, goOn] = await guide(['done', 'not-now', 'to-do', 'locked', 'locked', 'locked']);
  expect(some).toContain('Mesa for Larkfield');
  expect(some).toContain('Left to do: Step 3, Step 4, Step 5, and 1 more.');
  expect(goOn).toBe('Continue');
  const [none, again] = await guide(['done', 'not-now', 'done']);
  expect(none).toContain('It is all set up.');
  expect(again).toBe('Open the guide');
});

test('the bar says why, checks again, and shows for no other failure', async () => {
  let checks = 0;
  const bar = (code: 'managed_invalid' | 'not_found') => (
    <ManagedBar
      error={{ code, message: 'org.nam is not a key Mesa knows' }}
      busy={false}
      onCheck={() => {
        checks += 1;
      }}
    />
  );
  const byTestId = await renderWithMesa(bar('managed_invalid'), fakeBridge().bridge);
  const shown = byTestId('managed-bar')[0];
  expect(shown?.textContent).toContain('org.nam is not a key Mesa knows');
  expect(shown?.textContent).toContain('What is running keeps running.');
  await click([...(shown?.querySelectorAll('button') ?? [])].at(-1) as HTMLElement);
  expect(checks).toBe(1);
  const other = await renderWithMesa(bar('not_found'), fakeBridge().bridge);
  expect(other('managed-bar')).toEqual([]);
});
