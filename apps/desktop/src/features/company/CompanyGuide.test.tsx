// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { choose, click, failure, fill } from '@/lib/testing';
import { by, fakeSetup, leaveOut, next, open, refusal, step, text } from './guideFixture';

const state = (id: string) => by(`step-${id}`)?.dataset.state;
const said = (id: string) => document.getElementById(`company-${id}-said`)?.textContent;

test('every question is answered, looked over, then sent, and a change starts that again', async () => {
  const cli = fakeSetup();
  await open(cli);
  expect(step()).toBe('rules');
  expect(state('check')).toBe('locked');
  await next();
  expect(JSON.parse(cli.stdin[0] ?? '')).toEqual({ ask: true, guardrail: 'strict' });
  await leaveOut('library', 'sign-in', 'record');
  expect(step()).toBe('sharing');
  // Nothing is picked for the admin here.
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(true);
  await click(by('choice-company'));
  await next();
  expect(step()).toBe('check');
  expect(text()).toContain('Larkfield manages Mesa on this Mac');
  expect(text()).toContain('You left these out');
  expect(state('macs')).toBe('locked');
  await next();
  expect(step()).toBe('macs');
  expect((by('company-copy') as HTMLButtonElement).disabled).toBe(true);
  await choose(document.getElementById('company-product') ?? undefined, 'jamf');
  expect(by('company-message')?.textContent).toContain('--for=jamf');
  await click(by('company-save'));
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(true);
  await click(by('company-copy'));
  await next();
  expect(step()).toBe('people');
  await click(by('company-copy'));
  await next();
  expect(step()).toBe('end');
  await click(by('step-sharing'));
  await click(by('choice-off'));
  await next();
  expect(step()).toBe('check');
  expect(state('people')).toBe('locked');
  expect(cli.ran('company', 'welcome')).toEqual([]);
});

test('no rule at all is "Not now", and only skills need nothing on a Mac', async () => {
  const cli = fakeSetup();
  await open(cli);
  await click(by('check-ask'));
  await click(by('check-strict'));
  await next();
  expect(cli.ran('company', 'later')).toHaveLength(1);
  expect(cli.ran('company', 'set')).toEqual([]);
  expect(state('rules')).toBe('not-now');
});

test('a mistake is said under its field, and the step stays', async () => {
  const cli = fakeSetup({
    'company set': () => refusal('Type the domain alone.', { field: 'signIn.companies' }),
  });
  await open(cli);
  await click(by('step-sign-in'));
  await fill('company-ending-0', 'https://larkfield.example');
  await next();
  expect(document.getElementById('endings-said')?.textContent).toBe('Type the domain alone.');
  expect(document.querySelectorAll('[role="alert"]')).toHaveLength(1);
  expect(step()).toBe('sign-in');
});

test('an account of another ending says which, and adds it', async () => {
  let ends: string[] = [];
  const cli = fakeSetup();
  const works = cli.bridge;
  const bridge: typeof works = async (args, stdin) => {
    if (args[2] === 'set') ends = JSON.parse(stdin ?? '{}')['signIn.companies'];
    return args[2] === 'check' && !ends.includes('gull.example')
      ? refusal('Your account is not in the list.', { reason: 'company', company: 'gull.example' })
      : works(args, stdin);
  };
  await open({ ...cli, bridge });
  await click(by('step-sign-in'));
  await fill('company-ending-0', 'larkfield.example');
  await next();
  expect(text()).toContain('Google says your account belongs to gull.example.');
  await click(by('ending-reported'));
  expect(text()).not.toContain('not in the list');
  await next();
  expect(ends).toEqual(['larkfield.example', 'gull.example']);
  expect(text()).toContain('Work sign-in works');
  expect(text()).toContain('larkfield.example or gull.example can sign in');
});

test('a folder that cannot be used says why and can be passed by, then the file says so', async () => {
  const cli = fakeSetup();
  const works = cli.bridge;
  const bridge: typeof works = async (args, stdin) =>
    args[2] === 'check' ? failure('The folder is not there.') : works(args, stdin);
  await open({ ...cli, bridge }, '/Volumes/records/mesa');
  await next();
  await leaveOut('library', 'sign-in');
  await click(by('step-sharing'));
  await click(by('choice-off'));
  await next();
  await click(by('step-record'));
  await next();
  expect(JSON.parse(cli.stdin.at(-1) ?? '')).toEqual({
    'audit.sink': { dir: '/Volumes/records/mesa' },
    'audit.profiles': ['work'],
  });
  expect(text()).toContain('The folder is not there.');
  await click(
    [...document.querySelectorAll('button')].find(
      (each) => each.textContent === 'Go on without the test',
    ),
  );
  await next();
  expect(step()).toBe('macs');
  expect(text()).toContain('Not tested: Record of the work.');
});

test("a record's token goes on stdin alone, and goes nowhere but the try", async () => {
  const cli = fakeSetup();
  await open(cli);
  await click(by('step-record'));
  await click(by('choice-tool'));
  await fill('company-audit.sink.url', 'https://splunk.larkfield.example');
  await fill('company-record-key-0', 'invented-token');
  await next();
  expect(cli.stdin.map((given) => given.includes('invented-token'))).toEqual([false, true]);
  expect(JSON.stringify(cli.calls)).not.toContain('invented-token');
  expect(text()).toContain('The record is on');
  expect(text()).toContain('Whoever can open the folder can change the record.');
  expect(said('audit.sink.url')).toBeUndefined();
});
