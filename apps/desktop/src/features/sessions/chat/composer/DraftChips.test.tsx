// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { ChatComposer } from './ChatComposer';

test('a discarded draft offers Undo for five seconds, then its row closes', async () => {
  localStorage.setItem(
    'mesa.chat.dddddddd.stash',
    JSON.stringify({ text: 'Paint it', files: [], pastes: [] }),
  );
  const { bridge } = fakeBridge({});
  await renderWithMesa(
    <ChatComposer sessionId="dddddddd" acting={false} onSend={() => {}} />,
    bridge,
  );
  const shown = () => document.body.textContent?.includes('Draft discarded');
  const discard = document.querySelector<HTMLElement>('[aria-label="Discard saved draft"]');
  vi.useFakeTimers();
  try {
    await click(discard ?? undefined);
    await act(async () => vi.advanceTimersByTime(4999));
    expect(shown()).toBe(true);
    expect(document.querySelector('[inert]')).toBeNull();
    await act(async () => vi.advanceTimersByTime(1));
    expect(document.querySelector('[inert]')).not.toBeNull();
    await act(async () => vi.advanceTimersByTime(300));
    expect(shown()).toBe(false);
  } finally {
    vi.useRealTimers();
    localStorage.clear();
  }
});
