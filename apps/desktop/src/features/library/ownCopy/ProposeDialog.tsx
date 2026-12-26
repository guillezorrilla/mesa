import type { JoinedLibrary } from '@mesa/core';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { useCall } from '@/lib/calls/useCommand';
import { LibraryChange } from '../proposal/LibraryChange';
import { ProposalDialog } from '../proposal/ProposalDialog';
import { useOwnCopyDiff } from './useOwnCopyDiff';

/** The exact difference of an own copy, why it is better, and then its pull request. */
export function ProposeDialog(props: {
  library: JoinedLibrary;
  skill: string;
  onClose: () => void;
  onSent: () => void;
}) {
  const { library, skill } = props;
  const call = useCall();
  const look = useOwnCopyDiff(skill);
  const { diff, error } = look;
  return (
    <ProposalDialog
      ids={{
        dialog: 'library-propose',
        send: 'library-propose-send',
        sent: 'library-sent',
        fields: 'library',
      }}
      title={`Propose this to ${library.name}?`}
      description="It opens a pull request. Your change, your reason and your name are sent, and nothing else leaves this Mac."
      after={`When it is approved and merged there, everyone at ${library.name} gets it. This Mac goes on with your version.`}
      why="Why is it better?"
      placeholder={`Change ${skill}`}
      look={look}
      blocked={!diff || diff.behind || diff.files.length === 0}
      send={(words) => diff && call('library.propose', { skill, seen: diff.id, ...words })}
      onSent={props.onSent}
      onClose={props.onClose}
    >
      <ErrorLine>{error}</ErrorLine>
      {diff?.behind && (
        <p className="text-sm text-state-waiting">
          {library.name} changed this skill just now. Close this and read your version again.
        </p>
      )}
      {diff ? <LibraryChange files={diff.files} /> : !error && <Muted>Comparing...</Muted>}
    </ProposalDialog>
  );
}
