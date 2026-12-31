import type { ApiCollection, ApiWorkspace } from '@mesa/core/browser';
import { JarDialog } from '../jar/JarDialog';
import { CaptureDialog } from './CaptureDialog';
import { MockDialog } from './MockDialog';

export type LocalDialog = 'mock' | 'capture' | 'jar';

/** What only this Mac has for a workspace: its mock, its capture and what it keeps for sends. */
export function LocalDialogs({
  kind,
  workspace,
  add,
  close,
}: {
  kind: LocalDialog;
  workspace: ApiWorkspace;
  add: (items: { collections: ApiCollection[]; environments: [] }) => void;
  close: () => void;
}) {
  if (kind === 'mock')
    return <MockDialog requests={workspace.collections.flatMap((c) => c.requests)} close={close} />;
  if (kind === 'capture')
    return (
      <CaptureDialog
        add={(collection) => add({ collections: [collection], environments: [] })}
        close={close}
      />
    );
  return <JarDialog workspace={workspace} close={close} />;
}
