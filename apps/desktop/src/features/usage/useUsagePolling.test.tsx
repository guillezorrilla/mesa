// @vitest-environment happy-dom
import { act, useState } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { useUsagePolling } from './useUsagePolling';

const MINUTE = 60_000;
let front = true;
beforeEach(() => {
  front = true;
  vi.useFakeTimers();
  vi.spyOn(document, 'hasFocus').mockImplementation(() => front);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const pass = (minutes: number) => act(() => vi.advanceTimersByTimeAsync(minutes * MINUTE));
/** The window leaves the front, or returns to it. */
const inFront = (now: boolean) =>
  act(async () => {
    front = now;
    window.dispatchEvent(new Event(now ? 'focus' : 'blur'));
  });

/** The hook mounted: how often it has asked the providers, and how often it read the answers. */
async function polling() {
  const { bridge, calls } = fakeBridge({ 'usage limits': () => envelope({ agents: [] }) });
  let read = 0;
  const onPolled = async () => {
    read++;
  };
  function Polls() {
    useUsagePolling(onPolled);
    return null;
  }
  let changed = () => {};
  function Shown() {
    const [reads, setReads] = useState(0);
    changed = () => setReads(reads + 1);
    return (
      <PlaceContext value={{ ...THIS_MAC, reads }}>
        <Polls />
      </PlaceContext>
    );
  }
  await renderWithMesa(<Shown />, bridge);
  return {
    changed: () => act(async () => changed()),
    asked: () => calls.filter((args) => args.join(' ').includes('usage limits --poll')).length,
    read: () => read,
  };
}

test('in front it asks once after start, then every 15 minutes', async () => {
  const polls = await polling();
  expect(polls.asked()).toBe(1);
  expect(polls.read()).toBe(1);
  await pass(14);
  expect(polls.asked()).toBe(1);
  await pass(1);
  expect(polls.asked()).toBe(2);
  await pass(15);
  expect(polls.asked()).toBe(3);
  expect(polls.read()).toBe(3);
});

test('behind another window it asks nothing, and on return only past 5 minutes', async () => {
  const polls = await polling();
  await inFront(false);
  await pass(4);
  await inFront(true);
  expect(polls.asked()).toBe(1);
  await inFront(false);
  await pass(60);
  expect(polls.asked()).toBe(1);
  await inFront(true);
  expect(polls.asked()).toBe(2);
  await inFront(true);
  expect(polls.asked()).toBe(2);
});

test('started behind another window, it first asks once in front', async () => {
  front = false;
  const polls = await polling();
  expect(polls.asked()).toBe(0);
  await inFront(true);
  expect(polls.asked()).toBe(1);
});

test('a machine that was set up further is asked at once', async () => {
  const polls = await polling();
  await pass(1);
  await polls.changed();
  expect(polls.asked()).toBe(2);
  expect(polls.read()).toBe(2);
});
