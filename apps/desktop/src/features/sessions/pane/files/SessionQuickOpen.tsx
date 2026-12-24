import type { TreeRow } from '@mesa/core';
import { use } from 'react';
import { QuickOpen } from '@/features/files/quick/QuickOpen';
import { checkoutOf, projectOf } from '../sidePanels';
import { SessionFilesContext } from './sessionFiles';

/** Quick Open over the session's own worktree: the file opens beside the session. */
export function SessionQuickOpen(props: { row: TreeRow; onClose: () => void }) {
  const { row } = props;
  const files = use(SessionFilesContext);
  const project = projectOf(row);
  return (
    project && (
      <QuickOpen
        project={project}
        checkout={checkoutOf(row)}
        onOpen={(target, way) => files?.open(row.id, target, way)}
        onClose={props.onClose}
      />
    )
  );
}
