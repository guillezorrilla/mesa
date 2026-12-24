import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** A file in a checkout; without one it is in the project's own folder. */
export type FileThere = { project: string; checkout?: string; path: string };
/** The name its zoom is kept under. */
export const keptAs = ({ project, checkout, path }: FileThere) =>
  [project, checkout, path].join(':');

/** What the Mac can do with a file that is drawn. */
export function useViewerActions(where: FileThere) {
  const run = useRun();
  const { acting, act } = useAct();
  const { machine } = usePlace();
  return {
    acting,
    /** Finder, the clipboard's picture and the Mac's apps do not reach a machine's files. */
    away: acting || machine !== undefined,
    copyImage: () =>
      act(async () => {
        const copied = await run('files.copy', { ...where, image: true });
        return copied && said(`Copied ${where.path}`);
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
