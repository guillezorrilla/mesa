import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { use, useRef } from 'react';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import type { FileTab } from '@/features/files/tabs/tab';
import { useFileTabs, useTabsState } from '@/features/files/tabs/useFileTabs';
import { FileTree } from '@/features/files/tree/FileTree';
import { useCommand } from '@/lib/calls/useCommand';
import { PanelBody } from '../PanelBody';
import { areaOf } from '../useSidePanel';
import { SessionFilesContext } from './sessionFiles';

/** The files of the session's own worktree, each opened beside the session. */
export function FilesColumn(props: {
  session: string;
  project: string;
  checkout?: string;
  /** The file shown in the file area. */
  file?: FileTab;
  onSearch: (asked: FileAsked) => void;
}) {
  const { session, project, checkout, file } = props;
  const files = use(SessionFilesContext);
  const tabs = useFileTabs(areaOf(session, project));
  const { written } = useTabsState(tabs);
  const field = useRef<HTMLInputElement>(null);
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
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
        onSearch={props.onSearch}
        inputRef={field}
        fontSize={appearance.fileTreeFontSize}
      />
    </PanelBody>
  );
}
