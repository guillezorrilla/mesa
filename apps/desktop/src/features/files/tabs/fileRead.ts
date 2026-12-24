import type { Result, WorkspaceFile } from '@mesa/core';
import type { Call } from '@/lib/calls/useCommand';
import { loadMonaco, type Monaco } from '../editor/monaco/loadMonaco';
import { isMarkdown } from '../isMarkdown';
import type { FileTab } from './tab';
import type { createTabList } from './tabList';

/** A Markdown file longer than this opens as its source: drawing it would hold the window up. */
export const LARGE = 1_000_000;

/** Reads a tab's file for the first time, as text into its buffer or as what is drawn in its place. */
export function createFileRead(deps: {
  call: Call;
  place: (tab: FileTab) => { project: string; checkout?: string; path: string };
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
  /** The view a file opens in. The setting is asked for: the first file may be read before it is. */
  const firstView = async (path: string) => {
    if (!isMarkdown(path)) return 'edit';
    const config = await call('config.get');
    return config.ok && config.data.editor.markdown === 'source' ? 'edit' : 'preview';
  };

  const readNow = async (id: string, tab: FileTab, asked: boolean): Promise<void> => {
    // One asked for at a line, or as its source, is read as text.
    const viewed =
      tab.jump || tab.source
        ? undefined
        : await call('files.show', { ...place(tab), anySize: tab.anySize });
    if (viewed?.ok && viewed.data.kind !== 'text' && find(id)?.path === tab.path) {
      patch(id, { viewed: viewed.data, error: undefined });
      return;
    }
    const [result, monaco, view = 'edit'] =
      viewed && !viewed.ok
        ? [viewed]
        : await Promise.all([
            call('files.read', place(tab)),
            loadMonaco().catch((error: unknown) => String(error)),
            firstView(tab.path),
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
    const { readOnly, revision, text } = result.data;
    deps.keep(id, monaco, result.data, tab.path);
    const source = now.jump || text.length > LARGE;
    patch(id, {
      ready: true,
      readOnly,
      revision,
      error: undefined,
      view: source ? 'edit' : view,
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
