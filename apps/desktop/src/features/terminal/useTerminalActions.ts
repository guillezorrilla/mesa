import type { FileLink } from '@mesa/core';
import { said } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** How much of what a terminal showed last Copy last output takes. */
const LAST_LINES = 200;

/** What a terminal's menus do to what is printed in it. */
export function useTerminalActions(sessionId: string) {
  const { clipboard } = usePlatform();
  const run = useRun();
  const { act } = useAct();
  const copy = (text: string, what: string) =>
    act(async () => {
      await clipboard.write(text);
      return said(`Copied ${what}`);
    });
  return {
    copy,
    /** The last lines of its output, wrapped ones whole and without their colours. */
    copyLast: () =>
      act(async () => {
        const shown = await run('sessions.scrollback', {
          id: sessionId,
          lines: LAST_LINES,
          plain: true,
        });
        if (!shown) return undefined;
        await clipboard.write(shown.text);
        return said('Copied the last output');
      }),
    copyPath: ({ checkout, path }: FileLink) => copy(`${checkout}/${path}`, 'the path'),
    reveal: ({ project, checkout, path }: FileLink) =>
      act(async () => {
        await run('files.reveal', { project, checkout, path });
        return undefined;
      }),
  };
}
