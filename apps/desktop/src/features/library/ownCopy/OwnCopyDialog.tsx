import type { JoinedLibrary } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { LibraryChange } from '../proposal/LibraryChange';
import { useOwnCopyDiff } from './useOwnCopyDiff';

/** A copy that is not in use, which a session may have written: read first, then used. */
export function OwnCopyDialog(props: {
  library: JoinedLibrary;
  skill: string;
  onClose: () => void;
  onUsed: () => void;
}) {
  const { library, skill } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const { diff, error, setError, again } = useOwnCopyDiff(skill, true);
  return (
    <ActionDialog
      testId="library-own-copy"
      title={`Use your version of ${skill}?`}
      description={`This Mac then uses it in place of ${library.name}'s. Nothing is sent.`}
      size="medium"
      submit={{ label: 'Use it', testId: 'library-use-copy', disabled: acting || !diff }}
      onSubmit={() =>
        void act(async () => {
          if (!diff) return undefined;
          const result = await call('library.change', {
            skill,
            seen: diff.id,
            // What they read takes the library's change into account: it is made from that text now.
            from: diff.behind ? diff.path : undefined,
          });
          if (result.ok) props.onUsed();
          else {
            // What was read may have changed since: it is shown again before it can be used.
            setError(result.error.message);
            await again();
          }
          return undefined;
        })
      }
      onCancel={props.onClose}
    >
      <ErrorLine>{error}</ErrorLine>
      {diff?.behind && (
        <p className="text-sm text-state-waiting">
          {library.name} changed this skill after you made your version. What is taken out below may
          be theirs.
        </p>
      )}
      {diff ? <LibraryChange files={diff.files} /> : !error && <Muted>Comparing...</Muted>}
    </ActionDialog>
  );
}
