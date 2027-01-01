// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import { button, click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { type SessionFiles, SessionFilesContext } from '../../pane/files/sessionFiles';
import { ToolRow } from './ToolRow';

test('the file a step read opens beside the chat', async () => {
  const follow = vi.fn();
  const { bridge } = fakeBridge({});
  await renderWithMesa(
    <SessionFilesContext value={{ follow } as unknown as SessionFiles}>
      <ToolRow
        steps={[
          {
            id: 'r',
            kind: 'read',
            line: 'Read docs/tide.md',
            target: 'docs/tide.md',
            file: '/harbor/maps/docs/tide.md',
            status: 'done',
          },
        ]}
      />
    </SessionFilesContext>,
    bridge,
  );
  await click(button('tide.md'));
  expect(follow).toHaveBeenCalledWith('/harbor/maps/docs/tide.md', {});
});
