import type { LibraryInvitation } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { FactList } from '@/components/FactList';
import { Muted } from '@/components/Muted';
import { said } from '@/components/Toast';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';

/**
 * An invitation to a company's library, from a link anyone can make: whose repository it is and what
 * joining allows are read before anything is joined.
 */
export function JoinLibraryDialog(props: {
  invitation: string;
  onCancel: () => void;
  onJoined: () => void;
}) {
  const { invitation } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const [about, setAbout] = useState<LibraryInvitation>();
  const [error, setError] = useState<{ code: string; message: string }>();
  const look = useCallback(async () => {
    setError(undefined);
    const result = await call('library.join', { invitation });
    if (result.ok) setAbout(result.data);
    else setError(result.error);
  }, [call, invitation]);
  useEffect(() => void look(), [look]);
  if (!about)
    return (
      <ActionDialog
        testId="library-join"
        title={error ? 'This library cannot be opened' : 'Reading the invitation...'}
        description={
          error?.code === 'no_access'
            ? 'You need access to its repository first. Ask whoever invited you to give it to your GitHub account.'
            : 'Nothing is joined yet.'
        }
        submit={{ label: 'Try again', testId: 'library-join-again', disabled: !error }}
        onSubmit={() => void look()}
        onCancel={props.onCancel}
      >
        {error && (
          <p role="alert" className="break-words text-sm text-destructive">
            {error.message}
          </p>
        )}
      </ActionDialog>
    );
  const join = () =>
    act(async () => {
      setError(undefined);
      const result = await call('library.join', { invitation, yes: true });
      if (!result.ok) {
        setError(result.error);
        return undefined;
      }
      props.onJoined();
      return said(`Joined ${result.data.name}. Its skills are in every project now.`);
    });
  const { replaces } = about;
  return (
    <ActionDialog
      testId="library-join"
      title={replaces ? `This replaces the owner of ${replaces.name}` : `Join ${about.name}?`}
      description={about.means}
      size="wide"
      submit={{
        label: acting ? 'Joining...' : 'Join',
        testId: 'library-join-yes',
        disabled: acting || replaces !== undefined,
      }}
      onSubmit={() => void join()}
      onCancel={props.onCancel}
    >
      <FactList
        wide
        facts={[
          ['Repository', about.repository],
          ['Invited by', about.from ? `${about.from}, says the invitation` : 'It does not say'],
          [
            'Changes',
            about.way === 'signed'
              ? `Signed by two people. Owner: ${about.owner}`
              : "Pull requests there, by that repository's own rules",
          ],
          ['Skills', about.skills.join(', ') || 'None yet'],
        ]}
      />
      <Muted size="xs">
        {replaces
          ? 'It is not a first invitation. Ask someone you know there, in person or by phone. Then join in a terminal with mesa library join.'
          : 'Mesa cannot check who sent this. The company sees only what you propose. You can leave at any time in Settings.'}
      </Muted>
      {error && (
        <p role="alert" className="break-words text-sm text-destructive">
          {error.message}
        </p>
      )}
    </ActionDialog>
  );
}
