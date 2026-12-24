import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { use, useEffect, useRef } from 'react';
import type { FileTab } from '@/features/files/tabs/tab';
import { useFileTabs, useTabsState } from '@/features/files/tabs/useFileTabs';
import { FileTree } from '@/features/files/tree/FileTree';
import { useCommand } from '@/lib/calls/useCommand';
import { PanelBody } from './PanelBody';
import { SessionFilesContext } from './sessionFiles';
import { areaOf } from './useSidePanel';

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
  const { session, project, checkout, file } = props;
  const files = use(SessionFilesContext);
  const tabs = useFileTabs(areaOf(session, project));
  const { written } = useTabsState(tabs);
  const field = useRef<HTMLInputElement>(null);
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  // Coming back to the session runs this again: only a new one moves the keyboard.
  const answered = useRef<object>(undefined);
  useEffect(() => {
    if (!props.asked || answered.current === props.asked) return;
    answered.current = props.asked;
    field.current?.focus();
  }, [props.asked]);
  return (
    <PanelBody label="Session files">
      <FileTree
        project={project}
        checkout={checkout ?? ''}
        beside
        revision={written}
        opened={file}
        onOpen={(target, way) => files?.open(session, target, way)}
        onPreview={(path) => files?.preview(session, path)}
        onMoved={(from, to) => tabs.moved(checkout, from, to)}
        onRestored={() => file && void tabs.reload(file.id)}
        inputRef={field}
        fontSize={appearance.fileTreeFontSize}
      />
    </PanelBody>
  );
}
