import { said, warningOf } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/**
 * What the tree does to a file or a folder, through the commands the CLI has. `onMoved` hears a
 * path that is another's now (`to`), or gone (null), so an open file follows; `then` runs once an
 * action has succeeded and the tree shows it.
 */
export function useFileActions(props: {
  project: string;
  checkout: string;
  refresh: () => Promise<void>;
  onMoved: (path: string, to: string | null) => void;
}) {
  const where = { project: props.project, checkout: props.checkout || undefined };
  const run = useRun();
  const { clipboard } = usePlatform();
  const { acting, act } = useAct();
  const change = (
    task: () => Promise<Parameters<typeof warningOf>[0] | undefined>,
    then?: () => void,
    /** Before the tree is read again, which a large repository takes a while for. */
    done?: () => void,
  ) =>
    act(async () => {
      const result = await task();
      if (!result) return undefined;
      done?.();
      await props.refresh();
      then?.();
      return warningOf(result);
    });
  return {
    acting,
    create: (path: string, folder: boolean, then: () => void) =>
      change(() => run('files.create', { ...where, path, folder }), then),
    rename: (from: string, path: string, then: () => void) =>
      change(
        () => run('files.rename', { ...where, from, path }),
        then,
        () => props.onMoved(from, path),
      ),
    remove: (path: string, then: () => void) =>
      change(
        () => run('files.delete', { ...where, path }),
        then,
        () => props.onMoved(path, null),
      ),
    index: (action: 'stage' | 'unstage', path: string) =>
      change(() => run(`git.${action}`, { ...where, path })),
    copyIn: (folder: string, sources: string[]) =>
      change(() => run('files.import', { ...where, folder, sources })),
    copyText: (text: string, what: string) =>
      act(async () => {
        await clipboard.write(text);
        return said(`Copied ${what}`);
      }),
    copy: (path: string) =>
      act(async () => {
        const copied = await run('files.copy', { ...where, path });
        return copied && said(`Copied ${path}`);
      }),
    reveal: (path: string) =>
      act(async () => {
        await run('files.reveal', { ...where, path });
        return undefined;
      }),
  };
}
