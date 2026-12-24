import type { FileChange, Result, WorkspaceFile } from '@mesa/core';
import type { RefObject } from 'react';
import { type Message, warningOf } from '@/components/status/Toast';
import type { Call } from '@/lib/calls/useCommand';
import {
  colourAs,
  loadMonaco,
  type Monaco,
  modelOf,
  type TextModel,
  type ViewState,
} from '../editor/monaco/loadMonaco';
import { followEdit, type LineEndings, readEndings, textWithEndings } from './lineEndings';
import { replaceText } from './replaceText';
import {
  type AnyTab,
  type FileTab,
  type FileTarget,
  type FileView,
  idOf,
  isFile,
  keepTabs,
  restoredTabs,
  type TabsState,
} from './tab';

/** The most file tabs at once: past it the saved one looked at longest ago closes. */
const MOST_TABS = 20;
/** How long after the last key a file saves by itself. */
const IDLE_MS = 1000;

/** What outlives a tab's drawing: its text with its undo, its cursor and its scroll. */
export type FileBuffer = {
  monaco: Monaco;
  model: TextModel;
  view: RefObject<ViewState | null>;
};
type Kept = FileBuffer & {
  endings: LineEndings;
  /** The model's version that is on disk. */
  saved: number;
  timer?: number;
  writing?: Promise<void>;
};

/**
 * The open files of one place (a project's Files tab, or a session) and what is done to them:
 * opened, edited, saved, checked against the disk. It lives outside React, so nothing typed is
 * lost while its place is not drawn. Under `key` it keeps which files are open, never their text.
 */
export function createFileTabs(deps: {
  key: string;
  project: string;
  call: Call;
  tell: (message: Message | undefined) => void;
  autosave: () => boolean;
}) {
  const { key, project, call, tell } = deps;
  const buffers = new Map<string, Kept>();
  const reading = new Map<string, Promise<void>>();
  const listeners = new Set<() => void>();
  let state = restoredTabs(key);
  /** Every tab, the one shown last first. */
  let recent = state.tabs.map((tab) => tab.id);
  if (state.active) recent = [state.active, ...recent.filter((id) => id !== state.active)];

  const set = (next: TabsState) => {
    state = next;
    keepTabs(key, next);
    for (const listener of listeners) listener();
  };
  const find = (id: string | undefined) => {
    const tab = state.tabs.find((each) => each.id === id);
    return isFile(tab) ? tab : undefined;
  };
  const patch = (id: string, change: Partial<FileTab>) =>
    set({
      ...state,
      tabs: state.tabs.map((tab) => (tab.id === id && isFile(tab) ? { ...tab, ...change } : tab)),
    });
  const at = ({ checkout, path }: FileTarget) =>
    state.tabs.filter(isFile).find((tab) => tab.path === path && tab.checkout === checkout);
  const place = (tab: FileTab) => ({ project, checkout: tab.checkout, path: tab.path });
  const failed = (result: Result<unknown>) => {
    if (!result.ok) tell({ text: result.error.message, tone: 'alert' });
  };

  const drop = (id: string) => {
    const buffer = buffers.get(id);
    window.clearTimeout(buffer?.timer);
    buffers.delete(id);
    // Once React has let its editor go.
    if (buffer) setTimeout(() => buffer.model.dispose());
  };
  const remove = (ids: readonly string[]) => {
    ids.forEach(drop);
    recent = recent.filter((id) => !ids.includes(id));
    const tabs = state.tabs.filter((tab) => !ids.includes(tab.id));
    const active = tabs.some((tab) => tab.id === state.active) ? state.active : recent[0];
    set({ ...state, tabs, active });
    if (active) void read(active);
  };
  const add = (tab: AnyTab) => {
    recent = [tab.id, ...recent];
    set({ ...state, tabs: [...state.tabs, tab], active: tab.id, hidden: undefined });
  };
  const show = (id: string) => {
    recent = [id, ...recent.filter((each) => each !== id)];
    if (state.active !== id || state.hidden) set({ ...state, active: id, hidden: undefined });
  };

  const edited = (id: string) => {
    const buffer = buffers.get(id);
    const tab = find(id);
    if (!buffer || !tab) return;
    const dirty = buffer.model.getAlternativeVersionId() !== buffer.saved;
    if (dirty !== tab.dirty) patch(id, { dirty });
    window.clearTimeout(buffer.timer);
    if (dirty && deps.autosave() && !tab.conflict)
      buffer.timer = window.setTimeout(() => void save(id), IDLE_MS);
  };
  /** The buffer takes what is on disk, its edits dropped. */
  const take = (id: string, file: Pick<WorkspaceFile, 'text' | 'revision'>) => {
    const buffer = buffers.get(id);
    if (!buffer) return;
    replaceText(buffer.model, file.text);
    buffer.endings = readEndings(file.text);
    buffer.saved = buffer.model.getAlternativeVersionId();
    window.clearTimeout(buffer.timer);
    patch(id, {
      revision: file.revision,
      dirty: false,
      conflict: undefined,
      ...(find(id)?.view === 'compare' ? { view: 'edit' } : {}),
    });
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
    const [result, monaco] =
      viewed && !viewed.ok
        ? [viewed, undefined]
        : await Promise.all([
            call('files.read', place(tab)),
            loadMonaco().catch((error: unknown) => String(error)),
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
      if (asked) failed(result);
      remove([id]);
      return;
    }
    if (!monaco || typeof monaco === 'string') {
      patch(id, { error: `The editor did not load: ${monaco}` });
      return;
    }
    const { text, readOnly, revision } = result.data;
    const model = modelOf(monaco, text, tab.path, readOnly);
    const endings = readEndings(text);
    const { CRLF, LF } = monaco.editor.EndOfLineSequence;
    model.setEOL(endings.main === '\r\n' ? CRLF : LF);
    const buffer: Kept = {
      monaco,
      model,
      view: { current: null },
      endings,
      saved: model.getAlternativeVersionId(),
    };
    buffers.set(id, buffer);
    model.onDidChangeContent(({ changes }) => {
      followEdit(buffer.endings, changes);
      edited(id);
    });
    patch(id, { ready: true, readOnly, revision, error: undefined });
  };
  /** Reads a tab's file for the first time; one gone since the last run just closes. */
  const read = (id: string, asked = false) => {
    const tab = find(id);
    if (!tab || buffers.has(id)) return Promise.resolve();
    const run = reading.get(id) ?? readNow(id, tab, asked).finally(() => reading.delete(id));
    reading.set(id, run);
    return run;
  };

  /** Looks at the disk: a file with no edits takes what is there, one with edits asks. */
  const check = async (id: string, look: Call = call) => {
    const tab = find(id);
    const buffer = buffers.get(id);
    if (!tab?.revision || !buffer || buffer.writing) return;
    const known = tab.conflict?.disk?.revision ?? tab.revision;
    const result = await look('files.look', { ...place(tab), known });
    const now = find(id);
    // Saved or answered meanwhile: the next look tells.
    if (!now || buffer.writing || now.revision !== tab.revision) return;
    if (!result.ok) {
      if (result.error.code === 'not_found' && (!now.conflict || now.conflict.disk))
        patch(id, { conflict: {} });
      return;
    }
    const file = result.data;
    if (file.unchanged) {
      // Back after it was gone.
      if (now.conflict && !now.conflict.disk) patch(id, { conflict: undefined });
    } else if (!now.dirty || file.text === textWithEndings(buffer.model, buffer.endings))
      take(id, file);
    else patch(id, { conflict: { disk: { text: file.text, revision: file.revision } } });
  };

  const save = (id: string): Promise<void> => {
    const tab = find(id);
    const buffer = buffers.get(id);
    if (!tab?.revision || !buffer || tab.readOnly || tab.conflict) return Promise.resolve();
    window.clearTimeout(buffer.timer);
    // One write at a time: what was typed meanwhile goes with the next.
    if (buffer.writing) return buffer.writing.then(() => save(id));
    if (!tab.dirty) return Promise.resolve();
    const version = buffer.model.getAlternativeVersionId();
    const text = textWithEndings(buffer.model, buffer.endings);
    const { revision } = tab;
    const run = async () => {
      patch(id, { saving: true });
      const result = await call('files.write', { ...place(tab), text, revision });
      buffer.writing = undefined;
      patch(id, { saving: false });
      if (result.ok) {
        buffer.saved = version;
        patch(id, { revision: result.data.revision ?? revision });
        edited(id);
        tell(warningOf(result.data));
        set({ ...state, written: state.written + 1 });
      } else if (result.error.code === 'locked' || result.error.code === 'not_found')
        await check(id);
      // Not tried again by itself: the next key does.
      else failed(result);
    };
    buffer.writing = run();
    return buffer.writing;
  };

  /** Waits for a command that writes, tells its failure or its warning, and says it is done. */
  const wrote = async (asked: Promise<Result<FileChange & { warning?: string }>>) => {
    const result = await asked;
    if (!result.ok) {
      failed(result);
      return undefined;
    }
    tell(warningOf(result.data));
    set({ ...state, written: state.written + 1 });
    return result.data;
  };

  /** Edits that no save by itself is coming for. */
  const held = () =>
    state.tabs
      .filter(isFile)
      .filter((tab) => tab.dirty && (!deps.autosave() || Boolean(tab.conflict)));

  /** `from`, a file or a folder, is at `to` now, or gone. What was typed in it stays. */
  const moved = (checkout: string | undefined, from: string, to: string | null) => {
    const inside = state.tabs
      .filter(isFile)
      .filter(
        ({ path, ...tab }) =>
          tab.checkout === checkout && (path === from || path.startsWith(`${from}/`)),
      );
    if (to === null) {
      remove(inside.filter((tab) => !tab.dirty).map(({ id }) => id));
      for (const { id, dirty } of inside) if (dirty) void check(id);
      return;
    }
    for (const { id, path, viewed, readOnly } of inside) {
      const next = to + path.slice(from.length);
      patch(id, { path: next, viewed: viewed && { ...viewed, path: next } });
      const buffer = buffers.get(id);
      if (buffer && !readOnly) colourAs(buffer.monaco, buffer.model, next);
    }
  };

  const open = async (target: FileTarget) => {
    const open = at(target);
    let id = open?.id ?? idOf(target);
    const jump = target.line ? { line: target.line } : undefined;
    if (open) {
      if (jump) patch(id, { jump, view: 'edit' });
      show(id);
      void check(id);
    } else {
      // A renamed file's tab keeps the id of the path it had.
      while (find(id)) id += '+';
      const spare = [...recent].reverse().find((each) => {
        const tab = find(each);
        return tab && !tab.dirty && !tab.conflict;
      });
      if (state.tabs.filter(isFile).length >= MOST_TABS && spare) remove([spare]);
      add({
        id,
        path: target.path,
        checkout: target.checkout,
        view: 'edit',
        ready: false,
        dirty: false,
        saving: false,
        jump,
      });
    }
    await read(id, true);
  };

  return {
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    state: () => state,
    buffer: (id: string): FileBuffer | undefined => buffers.get(id),
    open,
    /** Shows a tool's tab, opened when it is not. */
    openTool: (id: string) =>
      state.tabs.some((tab) => tab.id === id) ? show(id) : add({ id, tool: true }),
    show: (id: string) => {
      show(id);
      void read(id).then(() => check(id));
    },
    /** Puts the area away as it is, to come back to. */
    hide: () => set({ ...state, hidden: true }),
    /** The tab shown before this one. */
    previous: () => recent[1],
    close: remove,
    /** Those of `ids` whose edits closing would lose, once they had the chance to save. */
    unsaved: async (ids: readonly string[]) => {
      if (deps.autosave()) await Promise.all(ids.map(save));
      return ids.filter((id) => find(id)?.dirty);
    },
    setView: (id: string, view: FileView) => patch(id, { view }),
    jumped: (id: string) => patch(id, { jump: undefined }),
    save,
    check,
    /** The editor lost the keyboard: a file that saves by itself does it now. */
    left: (id: string) => {
      if (deps.autosave()) void save(id);
    },
    /** An image over the size limit, shown all the same. */
    showLarge: async (id: string) => {
      patch(id, { anySize: true });
      await read(id, true);
    },
    /** An SVG as its text, or drawn again. */
    showSource: async (id: string, source: boolean) => {
      drop(id);
      patch(id, { source, viewed: undefined, ready: false, view: 'edit' });
      await read(id, true);
    },
    moved,
    /** What is on disk, the edits dropped. */
    reload: async (id: string) => {
      const tab = find(id);
      if (!tab) return;
      if (!buffers.has(id)) {
        await read(id, true);
        return;
      }
      const result = await call('files.read', place(tab));
      if (result.ok) take(id, result.data);
      else failed(result);
    },
    /** What is typed, over what is on disk now, or put back where the file is gone. */
    keepMine: async (id: string) => {
      const tab = find(id);
      const buffer = buffers.get(id);
      if (!tab?.conflict || !buffer) return;
      const { disk } = tab.conflict;
      const revision = disk?.revision ?? (await wrote(call('files.create', place(tab))))?.revision;
      if (!revision) return;
      // The file put back is empty until this save, so it counts as edited.
      if (!disk) buffer.saved = -1;
      patch(id, { revision, conflict: undefined, view: 'edit', dirty: true });
      await save(id);
    },
    rename: async (id: string, path: string) => {
      const tab = find(id);
      if (!tab) return false;
      const { revision, checkout, path: from } = tab;
      const asked = call('files.rename', { project, checkout, from, path, revision });
      if (!(await wrote(asked))) return false;
      moved(checkout, from, path);
      return true;
    },
    delete: async (id: string) => {
      const tab = find(id);
      if (!tab) return false;
      if (!(await wrote(call('files.delete', { ...place(tab), revision: tab.revision }))))
        return false;
      remove([id]);
      return true;
    },
    /** Whether leaving now would lose edits: those no save by itself is coming for. */
    holds: () => held().length > 0,
    /** Lets go of the edits `holds` asked about; the files stay listed. */
    discard: () => {
      for (const { id } of held()) {
        drop(id);
        patch(id, { ready: false, dirty: false, conflict: undefined, view: 'edit' });
      }
    },
  };
}

export type FileTabs = ReturnType<typeof createFileTabs>;
