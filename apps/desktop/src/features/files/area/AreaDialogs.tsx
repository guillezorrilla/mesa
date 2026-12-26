import { useTransition } from 'react';
import { DeleteFileDialog } from '../dialogs/DeleteFileDialog';
import { RenameFileDialog } from '../dialogs/RenameFileDialog';
import type { FileTabs } from '../tabs/fileTabs';
import { isFile } from '../tabs/tab';
import { useTabsState } from '../tabs/useFileTabs';
import { UnsavedFilesDialog } from '../UnsavedFilesDialog';
import type { AreaAsked } from './useFileArea';

/** The dialog for what the area asks before it does it. */
export function AreaDialogs(props: { tabs: FileTabs; asked: AreaAsked; onDone: () => void }) {
  const { tabs, asked, onDone } = props;
  const [busy, start] = useTransition();
  const open = useTabsState(tabs).tabs;
  /** Runs `work`, and stays to be tried again when it was refused. */
  const act = (work: () => Promise<boolean>) =>
    start(async () => {
      if (await work()) onDone();
    });
  if (asked.kind === 'close' || asked.kind === 'reload')
    return (
      <UnsavedFilesDialog
        onDiscard={() => {
          if (asked.kind === 'close') tabs.close(asked.ids);
          else void tabs.reload(asked.id);
          onDone();
        }}
        onCancel={onDone}
      />
    );
  const about = open.find((tab) => tab.id === asked.id);
  if (!isFile(about)) return null;
  return asked.kind === 'rename' ? (
    <RenameFileDialog
      path={about.path}
      busy={busy}
      onRename={(next) => act(() => tabs.rename(asked.id, next))}
      onCancel={onDone}
    />
  ) : (
    <DeleteFileDialog
      path={about.path}
      busy={busy}
      onDelete={() => act(() => tabs.delete(asked.id))}
      onCancel={onDone}
    />
  );
}
