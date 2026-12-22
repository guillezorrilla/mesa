import type { JoinedLibrary } from '@mesa/core';
import { ActionDialog } from '@/components/ActionDialog';
import { Muted } from '@/components/Muted';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { LibraryChange } from './LibraryChange';
import { useOwnCopyDiff } from './useOwnCopyDiff';

/** A copy that is not in use, which a session may have written: read first, then used. */
export function OwnCopyDialog(props: {
  library: JoinedLibrary;
  skill: string;
  onClose: () => void;
  onUsed: () => void;
}) {
  const { library, skill } = props;
  const run = useRun();
  const { acting, act } = useAct();
  const { diff, error } = useOwnCopyDiff(skill);
  return (
    <ActionDialog
      testId="library-own-copy"
      title={`Use your version of ${skill}?`}
      description={`This Mac then uses it in place of ${library.name}'s. Nothing is sent.`}
      size="list"
      submit={{ label: 'Use it', testId: 'library-use-copy', disabled: acting || !diff }}
      onSubmit={() =>
        void act(async () => {
          if (await run('library.change', { skill })) props.onUsed();
          return undefined;
        })
      }
      onCancel={props.onClose}
    >
      {diff ? <LibraryChange files={diff.files} /> : <Muted>{error ?? 'Comparing...'}</Muted>}
    </ActionDialog>
  );
}
