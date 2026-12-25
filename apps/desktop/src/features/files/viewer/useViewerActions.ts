import { said } from '@/components/status/Toast';
import type { FileAt } from '@/features/git/blame/useBlame';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** The name its zoom is kept under. */
export const keptAs = ({ project, checkout, path }: FileAt) => [project, checkout, path].join(':');

/** What the Mac can do with an open file. */
export function useViewerActions() {
  const run = useRun();
  const { acting, act } = useAct();
  const { machine } = usePlace();
  return {
    /** Finder, the clipboard's picture and the Mac's apps do not reach a machine's files. */
    away: acting || machine !== undefined,
    copyImage: (where: FileAt) =>
      act(async () => {
        const copied = await run('files.copy', { ...where, image: true });
        return copied && said(`Copied ${where.path}`);
      }),
    reveal: (where: FileAt) =>
      act(async () => {
        await run('files.reveal', where);
        return undefined;
      }),
    launch: (where: FileAt) =>
      act(async () => {
        await run('files.launch', where);
        return undefined;
      }),
  };
}
