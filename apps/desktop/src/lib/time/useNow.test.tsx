// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { AgoTime } from '@/components/figures/AgoTime';
import { fakeBridge, renderWithMesa } from '@/lib/testing';

test('an age on screen moves on by itself', async () => {
  vi.useFakeTimers({ now: new Date('2026-09-25T12:00:00Z') });
  try {
    await renderWithMesa(<AgoTime at="2026-09-25T11:55:00Z" />, fakeBridge({}).bridge);
    const said = () => document.querySelector('time')?.textContent;
    expect(said()).toBe('5m');
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(said()).toBe('6m');
  } finally {
    vi.useRealTimers();
  }
});
