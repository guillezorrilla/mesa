import type { Result, WorkspaceFile } from '@mesa/core';
import type { FileAt } from '@/features/git/blame/useBlame';
import type { Call } from '@/lib/calls/useCommand';
import { drawnAs } from '../drawnAs';
import { loadMonaco, type Monaco } from '../editor/monaco/loadMonaco';
import { firstView } from './firstView';
import type { FileTab } from './tab';
import type { createTabList } from './tabList';

/** Reads a tab's file for the first time, as text into its buffer or as what is drawn in its place. */
export function createFileRead(deps: {
  call: Call;
  place: (tab: FileTab) => FileAt;
  list: Pick<ReturnType<typeof createTabList>, 'find' | 'patch'>;
  /** Whether the tab has its buffer. */
  holds: (id: string) => boolean;
  keep: (id: string, monaco: Monaco, file: WorkspaceFile, path: string) => void;
  /** The file is not there: one gone since the last run just closes. */
  onGone: (id: string) => void;
  onFailed: (result: Result<unknown>) => void;
}) {
  const { call, place } = deps;
  const { find, patch } = deps.list;
  const reading = new Map<string, Promise<void>>();
  /** How Markdown opens. The setting is asked for: the first file may be read before it is. */
  const howMarkdown = async (path: string) => {
    const config = drawnAs(path) === 'markdown' ? await call('config.get') : undefined;
    return config?.ok ? config.data.editor.markdown : 'rendered';
  };

  const readNow = async (id: string, tab: FileTab, asked: boolean): Promise<void> => {
    // One asked for at a line is read as text, and so is an SVG, which is drawn from it.
    const viewed =
      tab.jump?.line || drawnAs(tab.path) === 'image'
        ? undefined
        : await call('files.show', { ...place(tab), anySize: tab.anySize });
    if (viewed?.ok && viewed.data.kind !== 'text' && find(id)?.path === tab.path) {
      patch(id, { viewed: viewed.data, error: undefined, view: 'edit' });
      return;
    }
    const [result, monaco, markdown = 'rendered'] =
      viewed && !viewed.ok
        ? [viewed]
        : await Promise.all([
            call('files.read', place(tab)),
            loadMonaco().catch((error: unknown) => String(error)),
            howMarkdown(tab.path),
          ]);
    const now = find(id);
    if (!now) return;
    // Renamed while it was read.
    if (now.path !== tab.path) return readNow(id, now, asked);
    if (!result.ok) {
      if (result.error.code !== 'not_found') {
        patch(id, { error: result.error.message });
        return;
      }
      if (asked) deps.onFailed(result);
      deps.onGone(id);
      return;
    }
    if (!monaco || typeof monaco === 'string') {
      patch(id, { error: `The editor did not load: ${monaco}` });
      return;
    }
    const { readOnly, revision, head, text } = result.data;
    deps.keep(id, monaco, result.data, tab.path);
    patch(id, {
      ready: true,
      readOnly,
      revision,
      head,
      error: undefined,
      view:
        now.view === 'changes'
          ? now.view
          : now.jump?.line
            ? 'edit'
            : firstView(tab.path, text.length, markdown),
    });
  };

  return (id: string, asked = false) => {
    const tab = find(id);
    if (!tab || deps.holds(id)) return Promise.resolve();
    const run = reading.get(id) ?? readNow(id, tab, asked).finally(() => reading.delete(id));
    reading.set(id, run);
    return run;
  };
}
