// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import { button, click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { type SessionFiles, SessionFilesContext } from '../../pane/files/sessionFiles';
import { ChatRow } from './ChatRow';

test('a root Makefile citation opens at its line and column in Chat', async () => {
  const follow = vi.fn();
  const { bridge } = fakeBridge({});
  const text = '[Build](Makefile:3:1) [Call](tel:5550100)';
  await renderWithMesa(
    <SessionFilesContext value={{ follow } as unknown as SessionFiles}>
      <ChatRow
        message={{ id: 'reply', from: 'agent', text, at: '2026-01-01T00:00:00Z' }}
        onCopyCode={() => {}}
      />
    </SessionFilesContext>,
    bridge,
  );
  await click(button('Build'));
  expect(follow).toHaveBeenCalledWith('./Makefile:3:1', {});
  expect([...document.querySelectorAll('button')].some((b) => b.textContent === 'Call')).toBe(
    false,
  );
});
