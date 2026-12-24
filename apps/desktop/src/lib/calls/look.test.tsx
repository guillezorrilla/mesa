// @vitest-environment happy-dom
import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { useBots } from '@/features/bots/useBots';
import {
  deferred,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  renderWithMesa,
  toastTexts,
} from '../testing';
import { useCommand } from './useCommand';

afterEach(() => {
  vi.useRealTimers();
});

/** The bots as the app reads them, with what tells it that a hook event landed. */
async function bots(answer: () => unknown) {
  const { bridge, calls } = fakeBridge({ 'bots list': answer });
  const platform = fakePlatform();
  let changed = () => {};
  platform.sessions.onChanged = async (handler) => {
    changed = handler;
    return () => {};
  };
  function Names() {
    const { bots } = useBots({ sessions: [], navigateLatest: () => {} });
    return <span data-testid="bots">{bots?.map((bot) => bot.name).join(', ')}</span>;
  }
  const byTestId = await renderWithMesa(<Names />, bridge, platform);
  return {
    toasts: () => toastTexts(byTestId),
    names: () => byTestId('bots')[0]?.textContent,
    event: () => act(async () => changed()),
    asked: () => calls.filter(([, group, verb]) => group === 'bots' && verb === 'list').length,
  };
}

test('fifty events while the bots are read are one more read, not fifty', async () => {
  const [first, second] = [deferred(), deferred()];
  const replies = [first, second];
  const { asked, event, names } = await bots(() => replies.shift()?.promise);
  for (let i = 0; i < 50; i++) await event();
  expect(asked()).toBe(1);
  await act(async () => first.resolve(envelope([{ name: 'scout' }])));
  expect(asked()).toBe(2);
  // Shown though more was asked for since: the events may never pause.
  expect(names()).toBe('scout');
  await act(async () => second.resolve(envelope([{ name: 'heron' }])));
  expect(asked()).toBe(2);
  expect(names()).toBe('heron');
});

test('a read that never answers is given up, and the one that waited runs', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  let answer: unknown = new Promise(() => {});
  const { asked, event, names } = await bots(() => answer);
  answer = envelope([{ name: 'scout' }]);
  await event();
  await act(async () => vi.advanceTimersByTimeAsync(110_000));
  expect(asked()).toBe(1);
  await act(async () => vi.advanceTimersByTimeAsync(20_000));
  expect(names()).toBe('scout');
});

test('a passing failure is told once, and only when it goes on, while an earlier answer shows', async () => {
  const late = 'the sessions could not be looked at just now';
  const busy = () => failure(late, 'internal');
  const good = () => envelope([{ name: 'scout' }]);
  let answer: () => unknown = good;
  const { event, names, toasts } = await bots(() => answer());
  answer = busy;
  await event();
  await event();
  expect([names(), toasts()]).toEqual(['scout', []]);
  await event();
  answer = () => failure('mesa bots list did not answer in 120 s', 'internal');
  await event();
  answer = busy;
  await event();
  expect(toasts()).toEqual([late]);
  // Over, so a later one is told again once it goes on.
  answer = good;
  await event();
  answer = busy;
  await event();
  expect(toasts()).toHaveLength(1);
});

test('one failed look is one failure, however many readers share it', async () => {
  let answer: () => unknown = () => envelope({ name: 'scout' });
  const { bridge } = fakeBridge({ 'bots show': () => answer() });
  const refresh: (() => Promise<void>)[] = [];
  function Show(props: { at: number }) {
    refresh[props.at] = useCommand('bots.show', { name: 'scout' }).refresh;
    return null;
  }
  const byTestId = await renderWithMesa(
    <>
      <Show at={0} />
      <Show at={1} />
      <Show at={2} />
    </>,
    bridge,
  );
  answer = () => failure('it is locked', 'locked');
  const all = () => act(async () => void (await Promise.all(refresh.map((again) => again()))));
  // The first one's look, and the one the other two share.
  await all();
  expect(toastTexts(byTestId)).toEqual([]);
  await all();
  expect(toastTexts(byTestId)).toEqual(['it is locked']);
});

test('two readers of one command share a read, and another argument has its own', async () => {
  const { bridge, calls } = fakeBridge({ 'bots show': () => new Promise(() => {}) });
  function Show(props: { name: string }) {
    useCommand('bots.show', { name: props.name });
    return null;
  }
  await renderWithMesa(
    <>
      <Show name="scout" />
      <Show name="scout" />
      <Show name="heron" />
    </>,
    bridge,
  );
  expect(calls.map((args) => args.at(-1)).sort()).toEqual(['heron', 'scout']);
});
