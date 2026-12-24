import { use } from 'react';
import { FileSearch } from '@/features/files/search/FileSearch';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import { useTextSizes } from '@/lib/calls/useTextSizes';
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
  const sizes = useTextSizes();
  return (
    <PanelBody label="Search in files">
      <FileSearch
        project={props.project}
        checkout={props.checkout}
        asked={props.asked}
        fontSize={sizes.tree}
        onOpen={(target, way) => files?.open(props.session, target, way)}
      />
    </PanelBody>
  );
}
