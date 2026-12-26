// @vitest-environment happy-dom
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { useLibraryTaking } from './useLibraryTaking';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('it looks once after start, then every 5 minutes', async () => {
  const { bridge, calls } = fakeBridge({ 'library take': () => envelope({ joined: false }) });
  function Takes() {
    useLibraryTaking();
    return null;
  }
  await renderWithMesa(<Takes />, bridge);
  const looked = () => calls.filter((args) => args.includes('library')).length;
  expect(looked()).toBe(1);
  await act(() => vi.advanceTimersByTimeAsync(10 * 60_000));
  expect(looked()).toBe(3);
});
