import type {
  CompanyPart,
  CompanyPartId,
  CompanySetup,
  CompanyStep,
  CompanyStepId,
} from '@mesa/core';
import { click, envelope, fakeBridge, fakePlatform, fill, renderWithMesa } from '@/lib/testing';
import { CompanyGuideScreen } from './CompanyGuideScreen';

const PARTS: CompanyPartId[] = ['rules', 'library', 'sharing', 'sign-in', 'record', 'server'];
const TITLES: Record<CompanyStepId, string> = {
  company: 'Your company',
  rules: 'Rules for agents',
  library: 'Shared skills and bots',
  sharing: 'Shared sessions',
  'sign-in': 'Work sign-in',
  record: 'Record of the work',
  server: 'Server',
  check: 'Look it over',
  macs: 'Turn it on for your Macs',
  people: 'Invite your people',
};
const NOTES: Partial<Record<CompanyPartId, string[]>> = {
  record: ['Whoever can open the folder can change the record.'],
  server: ['Pair the phone again.'],
};
export const LINK = 'mesa://library#invented';

export const refusal = (message: string, details: object = {}) => ({
  ok: false,
  error: { code: 'usage', message, details },
});

/** The CLI's setup in memory: what is answered, looked over and sent, as `mesa company` says it. */
export function fakeSetup(
  answers: Parameters<typeof fakeBridge>[0] = {},
  host: 'GitHub' | 'Bitbucket' = 'GitHub',
) {
  let name = '';
  const given: Record<string, Record<string, unknown>> = {};
  const later = new Set<string>();
  const passed = new Set<string>();
  const stdin: string[] = [];
  let checked = '';
  const sent: Record<string, string> = {};
  const now = () => JSON.stringify([given, [...later]]);
  const last = (args: string[]) => args.at(-1) ?? '';
  const setup = (): CompanySetup => {
    const picked = PARTS.filter((id) => id in given && !later.has(id));
    const answered = PARTS.every((id) => later.has(id) || id in given);
    const looked = answered && checked === now();
    const step = (id: CompanyStepId, open: boolean, done: boolean): CompanyStep => ({
      id,
      title: TITLES[id],
      state:
        later.has(id) && id !== 'server' ? 'not-now' : !open ? 'locked' : done ? 'done' : 'to-do',
      answer: done && open && !later.has(id) ? `${id} answered` : null,
    });
    const locks = picked.some((id) => id !== 'library');
    return {
      begun: name !== '',
      name,
      team: 'everyone',
      teams: [],
      steps: [
        step('company', true, name !== ''),
        ...PARTS.map((id) => step(id, name !== '', id in given || later.has(id))),
        step('check', answered, looked),
        step('macs', looked, sent.macs === now()),
        step('people', looked, sent.people === now()),
      ],
      parts: PARTS.map(
        (id): CompanyPart => ({
          id,
          title: TITLES[id],
          about: '',
          picked: picked.includes(id),
          done: id in given,
          passed: passed.has(id),
          answers: given[id] ?? {},
          notes: NOTES[id] ?? [],
        }),
      ),
      library: picked.includes('library')
        ? { host, repository: 'lark/mesa-library', access: 'https://host.example/access' }
        : null,
      messages: { macs: locks ? 'For the Macs' : null, people: 'Hi all! Open the link', link: '' },
      ask: given.rules?.ask !== false,
      ready: answered,
      locks,
      product: null,
      products: [
        { id: 'jamf', name: 'Jamf Pro', steps: ['Upload.'], guide: null, namesPeople: true },
      ],
      secret: null,
      untested: ['Uploading this file'],
    };
  };
  const answer = (change: () => void) => {
    change();
    return envelope(setup());
  };
  const { bridge, calls } = fakeBridge({
    company: () => envelope(setup()),
    'company parts': (args) =>
      answer(() => {
        name = args.find((arg) => arg.startsWith('--name='))?.slice(7) ?? '';
      }),
    'company set': (args, text = '') =>
      answer(() => {
        stdin.push(text);
        given[last(args)] = JSON.parse(text);
        later.delete(last(args));
        passed.delete(last(args));
        // It is asked before it is kept.
        if (last(args) === 'server') passed.add('server');
      }),
    'company later': (args) => answer(() => later.add(last(args))),
    'company checked': () =>
      answer(() => {
        checked = now();
      }),
    'company sent': (args) =>
      answer(() => {
        sent[last(args)] = now();
      }),
    'company check': (args, text = '') => {
      stdin.push(text);
      passed.add(last(args));
      return envelope({ part: last(args), passed: true, message: 'It works.', company: null });
    },
    'company message': (args) => envelope({ message: `For the Macs ${args.join(' ')}` }),
    'company file': () => envelope({ path: '/d', secret: null, namesPeople: true, untested: [] }),
    'company preview': () =>
      envelope({
        screen: {
          company: name,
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
          managedOnly: { org: { name } },
        },
      }),
    'library status': () => envelope({ joined: false }),
    ...answers,
  });
  const ran = (...words: string[]) =>
    calls.filter((args) => words.every((word, at) => args[at + 1] === word));
  return { bridge, calls, ran, stdin };
}

/** This Mac in the library, as `mesa library status` says it. */
export const joinedAt = (host: 'GitHub' | 'Bitbucket' = 'GitHub', more: object = {}) =>
  envelope({
    joined: true,
    name: 'Larkfield',
    host,
    url: `https://${host === 'GitHub' ? 'github.com' : 'bitbucket.org'}/lark/mesa-library`,
    repository: 'lark/mesa-library',
    way: 'pull-requests',
    asksApproval: null,
    rulesPage: null,
    skills: [{ name: 'tide-check', on: true }],
    ...more,
  });

export const text = () => document.body.textContent ?? '';
export const step = () => document.querySelector('[data-step]')?.getAttribute('data-step');
export const by = (id: string) =>
  document.querySelector<HTMLElement>(`[data-testid="${id}"]`) ?? undefined;
export const button = (words: string) =>
  [...document.querySelectorAll('button')].find((each) => each.textContent === words);
export const next = () => click(by('step-next'));
export const notNow = () => click(by('step-other'));

/** Opens the guide with the company named. */
export async function open(cli: ReturnType<typeof fakeSetup>, folder: string | null = null) {
  const platform = fakePlatform({ folder });
  await renderWithMesa(<CompanyGuideScreen onClose={() => {}} />, cli.bridge, platform);
  await fill('company-name', 'Larkfield');
  await next();
}
/** "Not now" for each of `parts`, by its step in the list; for the server that is Mesa's. */
export async function leaveOut(...parts: CompanyPartId[]) {
  for (const part of parts) {
    await click(by(`step-${part}`));
    await (part === 'server' ? next() : notNow());
  }
}
