import type { ShownFile } from '@mesa/core';
import { said } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** What the Mac can do with a file that is open but not as text. */
export function useViewerActions({ checkout, path }: ShownFile) {
  const where = { project: checkout.project, checkout: checkout.path, path };
  const run = useRun();
  const { acting, act } = useAct();
  const { clipboard } = usePlatform();
  const { machine } = usePlace();
  return {
    acting,
    /** Finder, the clipboard's picture and the Mac's apps do not reach a machine's files. */
    away: acting || machine !== undefined,
    copyPath: () =>
      act(async () => {
        await clipboard.write(`${checkout.path}/${path}`);
        return said('Copied the path');
      }),
    copyImage: () =>
      act(async () => {
        const copied = await run('files.copy', { ...where, image: true });
        return copied && said(`Copied ${path}`);
      }),
    reveal: () =>
      act(async () => {
        await run('files.reveal', where);
        return undefined;
      }),
    launch: () =>
      act(async () => {
        await run('files.launch', where);
        return undefined;
      }),
  };
}
