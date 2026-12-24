import { Activity, type ReactNode, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { DeleteFileDialog } from '../dialogs/DeleteFileDialog';
import { RenameFileDialog } from '../dialogs/RenameFileDialog';
import { useEditorSettings } from '../editor/useEditorSettings';
import type { FileTabs } from '../tabs/fileTabs';
import { type AnyTab, isFile } from '../tabs/tab';
import { useTabsState } from '../tabs/useFileTabs';
import { UnsavedFilesDialog } from '../UnsavedFilesDialog';
import { useOpenFile } from '../useOpenFile';
import { ConflictBanner } from './ConflictBanner';
import { FileBody } from './FileBody';
import { FileHeader } from './FileHeader';
import { FileTabStrip, type ToolFace } from './FileTabStrip';
import { tabActions } from './tabActions';
import { useAreaKeys } from './useAreaKeys';

type Asked =
  | { kind: 'close'; ids: readonly string[] }
  | { kind: 'reload' | 'rename' | 'delete'; id: string };

/**
 * The open files of one place as tabs, and the one shown under its header (CONTEXT.md, File area).
 * `tools` are tabs that hold something else, each kept as it was while another shows.
 */
export function FileArea(props: {
  tabs: FileTabs;
  project: string;
  /** The branch its files are on, when that is not the project's own folder. */
  branch?: string;
  tools?: Readonly<Record<string, ToolFace & { body: ReactNode }>>;
  /** Shows where to pick a file from. */
  onOpenFile: () => void;
  /** With no tab open. */
  empty?: ReactNode;
  /** At the end of the tabs. */
  end?: ReactNode;
  /** Its keys work wherever the keyboard is. */
  wholeScreen?: boolean;
  onMenu?: (open: boolean) => void;
}) {
  const { tabs, project, tools } = props;
  const state = useTabsState(tabs);
  const { settings, save, saving } = useEditorSettings();
  const [asked, setAsked] = useState<Asked>();
  const [busy, setBusy] = useState(false);
  const area = useRef<HTMLElement>(null);
  const { clipboard } = usePlatform();
  const toast = useToast();
  const openFile = useOpenFile();
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const file = isFile(shown) ? shown : undefined;

  const close = async (ids: readonly string[]) => {
    const unsaved = await tabs.unsaved(ids);
    if (unsaved.length) setAsked({ kind: 'close', ids });
    else tabs.close(ids);
  };
  const copyPath = async (path: string) => {
    try {
      await clipboard.write(path);
      toast('Copied the path', 'confirmation');
    } catch (error) {
      toast(`Could not copy the path: ${String(error)}`);
    }
  };
  const menuOf = (tab: AnyTab) =>
    tabActions(tab, state.tabs, settings, {
      close: (ids) => void close(ids),
      setView: (view) => {
        tabs.show(tab.id);
        tabs.setView(tab.id, view);
      },
      openOutside: () => {
        if (!isFile(tab)) return;
        const { checkout, path } = tab;
        const view = tabs.buffer(tab.id)?.view.current;
        const line = view?.cursorState[0]?.position.lineNumber;
        void openFile(project, { checkout, path, line }, { in: 'external' }, () => undefined);
      },
      reload: () =>
        isFile(tab) && tab.dirty
          ? setAsked({ kind: 'reload', id: tab.id })
          : void tabs.reload(tab.id),
      copyPath: () => isFile(tab) && void copyPath(tab.path),
      rename: () => setAsked({ kind: 'rename', id: tab.id }),
      remove: () => setAsked({ kind: 'delete', id: tab.id }),
      save: (key, on) => !saving && void save(key, on),
    });
  useAreaKeys({
    area,
    always: props.wholeScreen,
    onSave: () => file && void tabs.save(file.id),
    onClose: () => shown && void close([shown.id]),
    onPrevious: () => {
      const previous = tabs.previous();
      if (previous) tabs.show(previous);
    },
    onWrap: () => !saving && void save('wordWrap', !settings.wordWrap),
  });
  const about = state.tabs.find((tab) => asked && 'id' in asked && tab.id === asked.id);
  const path = isFile(about) ? about.path : '';
  const done = async (work: Promise<boolean>) => {
    setBusy(true);
    if (await work) setAsked(undefined);
    setBusy(false);
  };
  return (
    <section
      ref={area}
      aria-label="File area"
      data-panel-body
      tabIndex={-1}
      className="flex min-h-0 min-w-0 flex-1 flex-col bg-background outline-none"
    >
      <FileTabStrip
        tabs={state.tabs}
        active={state.active}
        tools={tools}
        menuOf={menuOf}
        onShow={tabs.show}
        onClose={(id) => void close([id])}
        onOpenFile={props.onOpenFile}
        end={props.end}
        onMenu={props.onMenu}
      />
      {file && (
        <>
          <FileHeader
            tab={file}
            branch={props.branch}
            autosave={settings.autosave}
            onCopyPath={() => void copyPath(file.path)}
            onView={(view) => tabs.setView(file.id, view)}
            onSave={() => void tabs.save(file.id)}
          />
          <ConflictBanner
            tab={file}
            onCompare={() => tabs.setView(file.id, file.view === 'compare' ? 'edit' : 'compare')}
            onReload={() => void tabs.reload(file.id)}
            onKeep={() => void tabs.keepMine(file.id)}
            onClose={() => tabs.close([file.id])}
          />
          <FileBody tabs={tabs} tab={file} project={project} settings={settings} />
        </>
      )}
      {Object.entries(tools ?? {}).map(
        ([id, { body }]) =>
          state.tabs.some((tab) => tab.id === id) && (
            <Activity key={id} mode={id === state.active ? 'visible' : 'hidden'}>
              {body}
            </Activity>
          ),
      )}
      {!shown && props.empty}
      {(asked?.kind === 'close' || asked?.kind === 'reload') && (
        <UnsavedFilesDialog
          onDiscard={() => {
            if (asked.kind === 'close') tabs.close(asked.ids);
            else void tabs.reload(asked.id);
            setAsked(undefined);
          }}
          onCancel={() => setAsked(undefined)}
        />
      )}
      {asked?.kind === 'rename' && (
        <RenameFileDialog
          path={path}
          busy={busy}
          onRename={(next) => void done(tabs.rename(asked.id, next))}
          onCancel={() => setAsked(undefined)}
        />
      )}
      {asked?.kind === 'delete' && (
        <DeleteFileDialog
          path={path}
          busy={busy}
          onDelete={() => void done(tabs.delete(asked.id))}
          onCancel={() => setAsked(undefined)}
        />
      )}
    </section>
  );
}
