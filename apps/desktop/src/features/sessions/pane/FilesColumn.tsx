import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { use, useEffect, useRef, useState } from 'react';
import { FileTree } from '@/features/files/browse/FileTree';
import { CreateFileDialog } from '@/features/files/dialogs/CreateFileDialog';
import type { FileTab } from '@/features/files/tabs/tab';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { PanelBody } from './PanelBody';
import { SessionFilesContext } from './sessionFiles';

/** The files of the session's own worktree, each opened beside the session. */
export function FilesColumn(props: {
  session: string;
  project: string;
  checkout?: string;
  /** The file shown in the file area. */
  file?: FileTab;
  /** A new one puts the keyboard in the field that finds a file. */
  asked?: object;
}) {
  const { session, project, checkout } = props;
  const files = use(SessionFilesContext);
  const field = useRef<HTMLInputElement>(null);
  const tree = useCommand('files.tree', { project, checkout });
  const run = useRun();
  const [creating, setCreating] = useState(false);
  const fontSize = (useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE)
    .fileTreeFontSize;
  useEffect(() => {
    if (props.asked) field.current?.focus();
  }, [props.asked]);
  return (
    <PanelBody label="Session files">
      <FileTree
        project={project}
        checkout={checkout ?? ''}
        onCheckout={() => undefined}
        tree={tree.data}
        busy={tree.busy}
        openedPath={props.file?.path}
        createDisabled={false}
        onCreate={() => setCreating(true)}
        onRefresh={() => void tree.refresh()}
        onOpen={(file) => files?.open(session, file)}
        goToRef={field}
        fontSize={fontSize}
      />
      {creating && (
        <CreateFileDialog
          busy={false}
          onCreate={async (path) => {
            if (!(await run('files.create', { project, checkout, path }))) return;
            setCreating(false);
            files?.open(session, { path });
          }}
          onCancel={() => setCreating(false)}
        />
      )}
    </PanelBody>
  );
}
