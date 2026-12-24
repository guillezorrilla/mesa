// @vitest-environment happy-dom
import type { Config, SignInStatus } from '@mesa/core';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { SessionStart } from '@/features/sessions/SessionStart';
import { SIGN_IN_FIRST, useRun } from '@/lib/calls/useCommand';
import {
  appearanceConfig,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { companyOf } from './company';
import { SignInBar } from './SignInBar';
import { SignInRow } from './SignInRow';
import { SignInContext, useSignIn } from './useSignIn';

const company = companyOf({
  ...(appearanceConfig({})().data as Config),
  managed: ['org.name', 'signIn.provider', 'signIn.required'],
  managedOnly: { org: { name: 'Larkfield' } },
} as Config);
if (!company) throw new Error('no company');

const OUT: SignInStatus = {
  provider: { id: 'google', name: 'Google', tested: true },
  required: true,
  locked: { reason: 'nobody', message: 'Larkfield asks you to sign in first' },
  person: null,
  checkedAt: null,
  goodUntil: null,
  lastError: null,
  waiting: null,
  problem: null,
};
const IN: SignInStatus = {
  ...OUT,
  locked: null,
  person: {
    id: 'https://accounts.google.com#1',
    name: 'Ines Moreau',
    email: 'ines@larkfield.example',
    company: 'larkfield.example',
  },
};

function Screen({ asked = true, running = 0 }: { asked?: boolean; running?: number }) {
  const rows = Array.from({ length: running }, () => ({ alive: true }));
  const signIn = useSignIn(asked, rows as never);
  const run = useRun();
  return (
    <SignInContext value={signIn}>
      <button type="button" onClick={() => void run('hooks.install')}>
        Refused
      </button>
      <SignInBar signIn={signIn} company={company} />
      {company && <SignInRow company={company} signIn={signIn} />}
      <SessionStart projects={PROJECTS} disabled={false} onOpen={() => {}} />
    </SignInContext>
  );
}

const bar = () => document.querySelector('[data-testid="sign-in-bar"]');
const row = () => document.querySelector('[data-testid="person-row"]')?.textContent;
const button = (text: string) => {
  const all = [...document.querySelectorAll('button')];
  const found = all.find((one) => one.textContent?.trim().startsWith(text));
  if (!found) throw new Error(`no button ${text}`);
  return found;
};
const canStart = () => {
  const start = document.querySelector<HTMLButtonElement>('button[type="submit"]');
  return start?.disabled === false;
};

async function show(status: () => SignInStatus, more: Parameters<typeof fakeBridge>[0] = {}) {
  const { bridge, calls } = fakeBridge({ 'sign-in status': () => envelope(status()), ...more });
  await renderWithMesa(<Screen running={3} />, bridge);
  await act(async () => {});
  return calls.filter((args) => args[1]?.startsWith('sign-'));
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('nobody signed in: the bar offers the provider, and nothing starts until it is done', async () => {
  let status = OUT;
  await show(() => status, {
    'sign-in': () => {
      status = IN;
      return envelope(IN);
    },
  });
  expect(bar()?.textContent).toContain('Sign in to start a session.');
  expect(bar()?.textContent).toContain('Larkfield asks for it on this Mac. What is running keeps');
  expect(row()).toContain('You are not signed in');
  expect(canStart()).toBe(false);
  await click(button('Sign in with Google'));
  expect(bar()).toBeNull();
  expect(canStart()).toBe(true);
  expect(row()).toContain('Ines Moreau');
  expect(row()).toContain('ines@larkfield.example, signed in with Google');
});

test('what a missing sign-in refuses names no command, and its alert goes once signed in', async () => {
  let status = OUT;
  await show(() => status, {
    'hooks install': () => failure('sign in first: run mesa sign-in', 'sign_in_required'),
    'sign-in': () => {
      status = IN;
      return envelope(IN);
    },
  });
  await click(button('Refused'));
  const alert = () => document.querySelector('[data-testid="toast"]')?.textContent;
  expect(alert()).toBe(SIGN_IN_FIRST);
  await click(button('Sign in with Google'));
  expect(alert()).toBeUndefined();
});

test('while the browser is open the bar has the link, and cancelling says nothing more', async () => {
  let status = OUT;
  let ended: (answer: unknown) => void = () => {};
  const url = 'https://accounts.google.com/o/oauth2/v2/auth?client_id=mesa';
  const { bridge } = fakeBridge({
    'sign-in status': () => envelope(status),
    'sign-in': () =>
      new Promise((done) => {
        status = { ...OUT, waiting: { url } };
        ended = done;
      }),
    'sign-in cancel': () => {
      status = OUT;
      ended(failure('cancelled', 'the sign-in was cancelled'));
      return envelope({ cancelled: true });
    },
  });
  const copied: string[] = [];
  const platform = fakePlatform();
  platform.clipboard.write = async (text: string) => {
    copied.push(text);
  };
  await renderWithMesa(<Screen />, bridge, platform);
  await click(button('Sign in with Google'));
  expect(bar()?.textContent).toContain('Go to your browser to sign in.');
  await act(() => vi.advanceTimersByTimeAsync(2_100));
  await click(button('Copy sign-in link'));
  expect(copied).toEqual([url]);
  await click(button('Cancel'));
  expect(bar()?.textContent).toContain('Sign in to start a session.');
  expect(document.body.textContent).not.toContain('was cancelled');
});

test('offline for too long: the bar asks to go online, and checks again', async () => {
  let status: SignInStatus = { ...IN, locked: { reason: 'grace_over', message: 'go online' } };
  await show(() => status);
  expect(bar()?.textContent).toContain('Go online to start a session.');
  expect(bar()?.textContent).toContain('Mesa has to check your Larkfield sign-in.');
  expect(canStart()).toBe(false);
  status = { ...status, lastError: 'invalid_client' };
  await click(button('Check again'));
  expect(bar()?.textContent).toContain('Update Mesa, or ask your IT team.');
  expect(bar()?.textContent).not.toContain('Go online');
  status = IN;
  await click(button('Check again'));
  expect(bar()).toBeNull();
});

test('signing out says what stops and what goes on', async () => {
  let status = IN;
  await show(() => status, {
    'sign-out': () => {
      status = OUT;
      return envelope({ signedOut: true });
    },
  });
  await click(button('Sign out'));
  const dialog = document.querySelector('[data-testid="sign-out-dialog"]');
  expect(dialog?.textContent).toContain('Sign out of Larkfield?');
  expect(dialog?.textContent).toContain(
    'You cannot start a session until you sign in again. Your 3 running sessions keep running.',
  );
  await click(document.querySelector('[data-testid="sign-out-confirm"]') as HTMLElement);
  expect(document.querySelector('[data-testid="sign-out-dialog"]')).toBeNull();
  expect(bar()?.textContent).toContain('Sign in to start a session.');
});

test('a provider nobody tried says so, and one that cannot work is for the IT team', async () => {
  const microsoft = { id: 'microsoft', name: 'Microsoft', tested: false } as const;
  await show(() => ({ ...OUT, provider: microsoft }));
  expect(bar()?.textContent).toContain('Sign in with Microsoft (untested)');
  document.body.replaceChildren();
  await show(() => ({ ...OUT, problem: 'this build of Mesa has no Google client of its own' }));
  expect(bar()?.textContent).toContain('Ask your IT team to fix the sign-in.');
  expect(bar()?.querySelector('button')).toBeNull();
});

test('without a provider nothing is asked and nothing shows', async () => {
  const { bridge, calls } = fakeBridge();
  await renderWithMesa(<Screen asked={false} />, bridge);
  await act(async () => {});
  expect(calls.filter((args) => args[1]?.startsWith('sign-'))).toEqual([]);
  expect(bar()).toBeNull();
  expect(row()).toBeUndefined();
  expect(canStart()).toBe(true);
});
