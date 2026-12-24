import type { ShownFile, WorkspaceFile } from '@mesa/core';
import { useRef, useState } from 'react';
import { type Message, said, warningOf } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';

/** Text in the editor, or what the viewer shows of a file that is not text. */
export type OpenFile = WorkspaceFile | ShownFile;

/** How a file is read: at a `line` or as its `source` it is text; a large image needs `anySize`. */
type How = { line?: number; checkout?: string; source?: boolean; anySize?: boolean };

/**
 * The Files tab's open file and its unsaved draft, over the same checked file commands as the CLI:
 * loading one (a later load wins), and saving, renaming or deleting it. Each command resolves to
 * the message to toast; `onWritten` runs once a rename or delete is done, and
 * `refresh` reloads the tree after any write.
 */
export function useOpenFile(props: {
  project: string;
  checkout: string;
  refresh: () => Promise<void>;
  onWritten: () => void;
}) {
  const { project, checkout, refresh } = props;
  const [opened, setOpened] = useState<OpenFile | null>(null);
  const [openCount, setOpenCount] = useState(0);
  const [draft, setDraft] = useState('');
  const loadRequest = useRef(0);
  const loading = useRef<{ path: string; how: How }>(undefined);
  const run = useRun();
  const text = opened && 'text' in opened ? opened : undefined;
  const dirty = Boolean(text && draft !== text.text);
  const asNow: How = { source: Boolean(text), anySize: Boolean(opened && 'bytes' in opened) };
  const where = { project, checkout: checkout || undefined };
  const load = async (path: string, how: How = {}) => {
    const request = ++loadRequest.current;
    loading.current = { path, how };
    const { line, source, anySize } = how;
    const at = { project, checkout: (how.checkout ?? checkout) || undefined, path };
    const read = async (): Promise<OpenFile | undefined> => {
      if (!line && !source) {
        const shown = await run('files.show', { ...at, anySize });
        if (shown?.kind !== 'text') return shown;
      }
      return run('files.read', { ...at, line });
    };
    const file = await read();
    if (request !== loadRequest.current) return;
    loading.current = undefined;
    if (!file) return;
    setOpenCount((count) => count + 1);
    setOpened(file);
    setDraft('text' in file ? file.text : '');
  };
  /** Any load still running is dropped. */
  const dropLoad = () => {
    loadRequest.current++;
    loading.current = undefined;
  };
  const close = () => {
    dropLoad();
    setOpened(null);
  };
  const save = async (): Promise<Message | undefined> => {
    if (!text) return undefined;
    const request = loadRequest.current;
    const result = await run('files.write', {
      ...where,
      path: text.path,
      text: draft,
      revision: text.revision,
    });
    if (!result) return undefined;
    // Another file opened meanwhile: this one's header must not return over its text.
    if (request === loadRequest.current)
      setOpened(
        (last) =>
          last && {
            ...last,
            text: draft,
            lines: draft.split('\n').length,
            revision: result.revision ?? text.revision,
          },
      );
    await refresh();
    return warningOf(result);
  };
  const openExternally = async (): Promise<Message | undefined> => {
    if (!text) return undefined;
    const result = await run('files.open', { ...where, path: text.path, line: text.targetLine });
    return result && said(`Opened ${text.path} externally`, result);
  };
  /**
   * The tree moved `from`, a file or a folder, to `to`, or removed it. What was typed or opened while
   * it did stays: only the open file's path changes.
   */
  const moved = (from: string, to: string | null) => {
    const covers = (path: string) => path === from || path.startsWith(`${from}/`);
    setOpened((last) => {
      if (!last || !covers(last.path)) return last;
      return to === null ? null : { ...last, path: to + last.path.slice(from.length) };
    });
    // One still being read from where it was is read from where it is now, or not at all.
    const read = loading.current;
    if (!read || !covers(read.path)) return;
    if (to === null) dropLoad();
    else void load(to + read.path.slice(from.length), read.how);
  };
  /** The same file read again as it is now, text still as text. */
  const reload = async () => {
    if (opened) await load(opened.path, { ...asNow, line: text?.targetLine });
  };
  const rename = async (path: string): Promise<Message | undefined> => {
    if (!opened) return undefined;
    const result = await run('files.rename', {
      ...where,
      from: opened.path,
      path,
      revision: text?.revision,
    });
    if (!result) return undefined;
    props.onWritten();
    await refresh();
    await load(path, asNow);
    return warningOf(result);
  };
  const remove = async (): Promise<Message | undefined> => {
    if (!opened) return undefined;
    const result = await run('files.delete', {
      ...where,
      path: opened.path,
      revision: text?.revision,
    });
    if (!result) return undefined;
    props.onWritten();
    setOpened(null);
    await refresh();
    return warningOf(result);
  };
  return {
    opened,
    text,
    openCount,
    draft,
    setDraft,
    dirty,
    load,
    reload,
    close,
    save,
    openExternally,
    moved,
    rename,
    remove,
  };
}
