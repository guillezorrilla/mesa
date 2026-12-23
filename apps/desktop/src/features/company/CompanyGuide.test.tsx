// @vitest-environment happy-dom
import type { CompanyPart, CompanyPartId, CompanySetup } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { CompanyGuideScreen } from './CompanyGuideScreen';

const TITLES: Record<CompanyPartId, string> = {
  rules: 'Rules for agents',
  sharing: 'Sharing',
  'sign-in': 'Sign-in',
  record: 'Activity record',
  library: 'Shared skills and bots',
};
const LINK = 'mesa://library#invented';

const refusal = (message: string, field?: string) => ({
  ok: false,
  error: { code: 'usage', message, details: { field } },
});

/** The CLI's setup in memory: what is picked and answered, as `mesa company` says it. */
function fakeSetup(answers: Parameters<typeof fakeBridge>[0] = {}) {
  let name = '';
  let picked: string[] = [];
  const given: Record<string, Record<string, unknown>> = {};
  const passed = new Set<string>();
  const stdin: string[] = [];
  const setup = (): CompanySetup => ({
    begun: picked.length > 0,
    name,
    team: 'everyone',
    teams: [],
    parts: (Object.keys(TITLES) as CompanyPartId[]).map(
      (id): CompanyPart => ({
        id,
        title: TITLES[id],
        about: '',
        picked: picked.includes(id),
        done: id in given,
        passed: passed.has(id),
        answers: given[id] ?? {},
        notes: [],
      }),
    ),
    ask: given.rules?.ask !== false,
    ready: picked.every((id) => id in given),
    locks: picked.some((id) => id !== 'library'),
    product: null,
    products: [
      { id: 'jamf', name: 'Jamf Pro', steps: ['Click Upload.'], guide: null, namesPeople: true },
      { id: 'jumpcloud', name: 'JumpCloud', steps: ['Add it.'], guide: null, namesPeople: false },
    ],
    secret: null,
    untested: ['Every device management product'],
  });
  const { bridge, calls } = fakeBridge({
    company: () => envelope(setup()),
    'company parts': (args) => {
      name = args.find((arg) => arg.startsWith('--name='))?.slice(7) ?? '';
      if (!name) return refusal('Type your company name.', 'name');
      picked = args.slice(args.indexOf('--') + 1);
      if (picked.includes('rules')) given.rules = { guardrail: 'strict' };
      return envelope(setup());
    },
    'company set': (args, text = '') => {
      stdin.push(text);
      given[args.at(-1) ?? ''] = JSON.parse(text);
      return envelope(setup());
    },
    'company check': (args, text = '') => {
      stdin.push(text);
      const part = args.at(-1) ?? '';
      passed.add(part);
      return envelope({ part, passed: true, message: 'It works.', asksApproval: true });
    },
    ...answers,
  });
  const ran = (...words: string[]) =>
    calls.filter((args) => words.every((word, at) => args[at + 1] === word));
  return { bridge, calls, ran, stdin };
}

const text = () => document.body.textContent ?? '';
const step = () => document.querySelector('[data-step]')?.getAttribute('data-step');
const by = (id: string) =>
  document.querySelector<HTMLElement>(`[data-testid="${id}"]`) ?? undefined;
const next = () => click(by('step-next'));
const settled = () => act(async () => new Promise((done) => setTimeout(done, 1000)));

async function open(cli: ReturnType<typeof fakeSetup>, folder: string | null = null) {
  await renderWithMesa(
    <CompanyGuideScreen onClose={() => {}} />,
    cli.bridge,
    fakePlatform({ folder }),
  );
}
async function pick(...parts: CompanyPartId[]) {
  await fill('company-name', 'Larkfield');
  for (const part of parts) await click(by(`check-${part}`));
  await next();
}

test('rules and a new library: defaults are enough, and the repository is named before it is made', async () => {
  let joined = false;
  const cli = fakeSetup({
    'library status': () =>
      envelope(
        joined
          ? {
              joined,
              name: 'Larkfield',
              host: 'GitHub',
              url: 'https://github.com/lark/mesa-library',
            }
          : { joined },
      ),
    'library start': (args) => {
      if (args.includes('--look'))
        return envelope({ host: 'GitHub', account: 'ines', repository: 'lark/mesa-library' });
      joined = true;
      return envelope({ invitation: LINK });
    },
  });
  await open(cli);
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(true);
  await pick('rules', 'library');
  expect(step()).toBe('rules');
  await next();
  expect(JSON.parse(cli.stdin[0] ?? '')).toEqual({ ask: true, guardrail: 'strict' });
  expect(step()).toBe('library');
  await fill('company-library.company', 'lark');
  await next();
  expect(text()).toContain('lark/mesa-library with the account ines');
  expect(cli.ran('library', 'start').every((args) => args.includes('--look'))).toBe(true);
  expect(by('step-next')?.textContent).toBe('Make it on GitHub');
  await next();
  expect(cli.ran('library', 'start')).toHaveLength(2);
  expect(by('step-works')).toBeDefined();
  await settled();
  expect(step()).toBe('finish');
  expect((by('company-save') as HTMLButtonElement).disabled).toBe(true);
});

test('a mistake is said under its field, and the step stays', async () => {
  const cli = fakeSetup({
    'company set': () => refusal('Type the domain alone.', 'signIn.companies'),
  });
  await open(cli);
  await click(by('check-sign-in'));
  await next();
  expect(document.getElementById('company-name-said')?.textContent).toBe('Type your company name.');
  await fill('company-name', 'Larkfield');
  await next();
  await fill('company-signIn.companies', 'https://larkfield.example');
  await next();
  expect(document.getElementById('company-signIn.companies-said')?.textContent).toBe(
    'Type the domain alone.',
  );
  expect(document.querySelectorAll('[role="alert"]')).toHaveLength(1);
  expect(step()).toBe('sign-in');
});

test('a try that fails says why and can be passed by; one that worked is not done again', async () => {
  let works = false;
  const cli = fakeSetup();
  const check = cli.bridge;
  const bridge: typeof check = async (args, stdin) =>
    args[2] === 'check' && !works ? failure('The folder is not there.') : check(args, stdin);
  await open({ ...cli, bridge }, '/Volumes/records/mesa');
  await pick('record');
  expect(text()).toContain('can read, change or delete the record');
  expect(text()).not.toContain('personal work');
  await click(by('record-folder'));
  expect(text()).toContain('mesa');
  expect(text()).not.toContain('/Volumes/records');
  await next();
  expect(text()).toContain('The folder is not there.');
  const anyway = [...document.querySelectorAll('button')].find(
    (button) => button.textContent === 'Go on without the test',
  );
  await click(anyway);
  expect(step()).toBe('finish');
  expect(text()).toContain('Not tested: ');
  works = true;
  const back = () =>
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'Back');
  await click(back());
  await next();
  await settled();
  expect(step()).toBe('finish');
  expect(text()).not.toContain('Not tested: ');
  await click(back());
  await next();
  expect(step()).toBe('finish');
  expect(cli.ran('company', 'check')).toHaveLength(1);
});

test('everything of the first profile is picked by hand, with a warning, and JumpCloud names nobody', async () => {
  const cli = fakeSetup();
  await open(cli, '/Volumes/records/mesa');
  await pick('record');
  await click(by('record-folder'));
  await click(by('choice-default'));
  expect(text()).toContain("people's personal work");
  await next();
  expect(JSON.parse(cli.stdin[0] ?? '')).toEqual({
    'audit.sink': { dir: '/Volumes/records/mesa' },
    'audit.profiles': ['default'],
  });
  await settled();
  const product = document.querySelector<HTMLElement>('[aria-label="Your device management"]');
  await choose(product ?? undefined, 'jumpcloud');
  expect(text()).toContain('will not say who did what');
  await choose(product ?? undefined, 'jamf');
  expect(text()).not.toContain('will not say who did what');
});

test("a record's token goes on stdin alone, and goes nowhere but the try", async () => {
  const cli = fakeSetup();
  await open(cli);
  await pick('record');
  await choose(document.getElementById('company-record-kind') ?? undefined, 'splunk');
  await fill('company-audit.sink.url', 'https://splunk.larkfield.example');
  await fill('company-record-key-0', 'invented-token');
  await next();
  expect(cli.stdin.map((said) => said.includes('invented-token'))).toEqual([false, true]);
  expect(JSON.stringify(cli.calls)).not.toContain('invented-token');
  await settled();
});

test('a library alone ends with its invitation, and says that nothing is locked', async () => {
  const cli = fakeSetup();
  await open(cli);
  await pick('library');
  await click(by('choice-have'));
  await fill('company-library.invitation', LINK);
  await next();
  await settled();
  expect(text()).toContain('Nothing is locked.');
  expect(by('company-invitation')?.textContent).toContain('invented');
  expect(by('company-save')).toBeUndefined();
});

test('the preview says it is one, and turns nothing on', async () => {
  const cli = fakeSetup({
    'company preview': () =>
      envelope({
        screen: {
          company: 'Larkfield',
          sets: ['Agents ask before they act'],
          sees: [],
          hides: ['What you ask an agent'],
          record: false,
          signIn: false,
          will: [],
          sends: null,
          needs: { recordKey: null, shareKey: false },
        },
        settings: {
          managed: ['org.name', 'guardrail'],
          managedOnly: { org: { name: 'Larkfield' } },
        },
      }),
  });
  await open(cli);
  await pick('rules');
  await next();
  await click(by('company-preview-open'));
  expect(text()).toContain('Preview. Nothing changed on this Mac.');
  expect(text()).toContain('Agents ask before they act');
  await click(by('company-preview-close'));
  expect(cli.ran('company', 'welcome')).toEqual([]);
});
