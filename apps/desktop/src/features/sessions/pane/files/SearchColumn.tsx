import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { use } from 'react';
import { FileSearch } from '@/features/files/search/FileSearch';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import { useCommand } from '@/lib/calls/useCommand';
import { PanelBody } from '../PanelBody';
import { SessionFilesContext } from './sessionFiles';

/** Search in the files of the session's own worktree, each hit opened beside the session. */
export function SearchColumn(props: {
  session: string;
  project: string;
  checkout?: string;
  asked?: FileAsked;
}) {
  const files = use(SessionFilesContext);
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  return (
    <PanelBody label="Search in files">
      <FileSearch
        project={props.project}
        checkout={props.checkout}
        asked={props.asked}
        fontSize={appearance.fileTreeFontSize}
        onOpen={(target, way) => files?.open(props.session, target, way)}
      />
    </PanelBody>
  );
}
