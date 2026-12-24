import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';
import { FileArea } from './area/FileArea';
import { FileSearch } from './browse/FileSearch';
import { FilesSidePanel } from './browse/FilesSidePanel';
import { FileTree } from './browse/FileTree';
import { useFilePanes } from './browse/useFilePanes';
import { CreateFileDialog } from './dialogs/CreateFileDialog';
import { FilesEmptyState } from './FilesEmptyState';
import type { FileTabs } from './tabs/fileTabs';
import { type FileTarget, isFile } from './tabs/tab';
import { useTabsState } from './tabs/useFileTabs';
import { type OpenWay, useOpenFile } from './useOpenFile';

/**
 * A two-pane repository browser over the same checked file commands as the CLI: the tree and the
 * search of the checkout picked, and the project's open files (`tabs`, the project page's own, so
 * they stay as they are while another of its tabs shows).
 */
export function FilesTab(props: {
  project: string;
  /** The project's own folder, which a file opened there does not name. */
  root?: string;
  tabs: FileTabs;
  target?: FileTarget;
}) {
  const { project, root, tabs } = props;
  const [checkout, setCheckout] = useState('');
  const { pane, setPane, focusPane, goToInput, searchInput } = useFilePanes();
  const [creating, setCreating] = useState(false);
  const [busy, setBusy] = useState(false);
  const config = useCommand('config.get');
  const treeFontSize =
    config.data?.appearance.fileTreeFontSize ?? DEFAULT_APPEARANCE.fileTreeFontSize;
  const here = { project, checkout: checkout || undefined };
  const tree = useCommand('files.tree', here);
  const { refresh } = tree;
  const state = useTabsState(tabs);
  const [written, setWritten] = useState(state.written);
  useEffect(() => {
    if (state.written === written) return;
    setWritten(state.written);
    void refresh();
  }, [state.written, written, refresh]);
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const file = isFile(shown) ? shown : undefined;
  const openFile = useOpenFile();
  const open = (target: FileTarget, way: OpenWay = {}) =>
    void openFile(project, { ...target, checkout: here.checkout }, way, tabs.open);
  const goTo = useEffectEvent((target: FileTarget) => {
    const own = target.checkout === root ? undefined : target.checkout;
    setCheckout(own ?? '');
    void tabs.open({ ...target, checkout: own });
  });
  useEffect(() => {
    if (props.target) goTo(props.target);
  }, [props.target]);
  // The file shown when the screen opens was only listed until now.
  useEffect(() => {
    const { active } = tabs.state();
    if (active) tabs.show(active);
  }, [tabs]);
  return (
    <section
      data-testid="files-workspace"
      aria-label="Files"
      className="flex h-[calc(100vh-13rem)] min-h-[30rem] overflow-hidden rounded-lg border bg-card/40"
    >
      <FilesSidePanel pane={pane} onPane={setPane}>
        {pane === 'files' ? (
          <FileTree
            key={checkout}
            project={project}
            checkout={checkout}
            onCheckout={setCheckout}
            tree={tree.data}
            busy={tree.busy}
            openedPath={file && (file.checkout ?? '') === checkout ? file.path : undefined}
            createDisabled={false}
            onCreate={() => setCreating(true)}
            onRefresh={() => void refresh()}
            onOpen={open}
            goToRef={goToInput}
            fontSize={treeFontSize}
          />
        ) : (
          <FileSearch
            key={checkout}
            project={project}
            checkout={here.checkout}
            inputRef={searchInput}
            fontSize={treeFontSize}
            onOpen={open}
          />
        )}
      </FilesSidePanel>
      <FileArea
        tabs={tabs}
        project={project}
        wholeScreen
        onOpenFile={() => focusPane('files')}
        empty={
          <FilesEmptyState onGoTo={() => focusPane('files')} onSearch={() => focusPane('search')} />
        }
      />
      {creating && (
        <CreateFileDialog
          busy={busy}
          onCreate={(path) => {
            setBusy(true);
            void tabs.create({ path, checkout: here.checkout }).then((made) => {
              setBusy(false);
              if (made) setCreating(false);
            });
          }}
          onCancel={() => setCreating(false)}
        />
      )}
    </section>
  );
}
