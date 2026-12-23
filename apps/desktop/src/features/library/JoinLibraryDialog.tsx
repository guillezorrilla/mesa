import type { LibraryInvitation } from '@mesa/core';
import { EyeOff, Library, LogOut } from 'lucide-react';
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
            ? 'You need access to its repository first. Ask whoever invited you to give it to your account there.'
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
  const { replaces, moves } = about;
  const join = () =>
    act(async () => {
      setError(undefined);
      const result = await call('library.join', { invitation, yes: true, place: moves?.to });
      if (!result.ok) {
        setError(result.error);
        return undefined;
      }
      props.onJoined();
      return said(
        moves
          ? `${result.data.name}'s library is at ${moves.to} now.`
          : `Joined ${result.data.name}. Its skills are in every project now.`,
      );
    });
  return (
    <ActionDialog
      testId="library-join"
      title={
        replaces
          ? `This replaces the owner of ${replaces.name}`
          : moves
            ? `Did ${about.name}'s library move?`
            : `Join ${about.name}?`
      }
      description={
        about.from
          ? `The invitation says it is from ${about.from}. Mesa cannot check who sent it.`
          : 'It does not say who sent it, and Mesa cannot check.'
      }
      size="wide"
      cancel="Not now"
      submit={{
        label: moves
          ? acting
            ? 'Changing over...'
            : 'Use the new place'
          : acting
            ? 'Joining...'
            : 'Join',
        testId: 'library-join-yes',
        disabled: acting || replaces !== undefined,
      }}
      onSubmit={() => void join()}
      onCancel={props.onCancel}
    >
      {moves && (
        <p className="text-sm">
          The new place has the version you have. That does not show who made it: anyone who could
          open the old place could copy it. If you did not expect this, ask someone you know there
          first.
        </p>
      )}
      {!replaces && !moves && (
        <ul className="grid gap-3 text-sm">
          {[
            [Library, 'You get the skills and bots your colleagues share.'] as const,
            [
              EyeOff,
              `${about.name} sees only what you choose to share, and none of your settings are locked.`,
            ] as const,
            [LogOut, 'You can leave at any time in Settings.'] as const,
          ].map(([Icon, line]) => (
            <li key={line} className="flex gap-3">
              <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
              {line}
            </li>
          ))}
        </ul>
      )}
      <div className="grid gap-2 rounded-lg border px-4 py-3 text-sm">
        <FactList
          wide
          facts={[
            ['It was at', moves?.from],
            [moves ? 'It is now at' : 'It is at', about.repository],
            ['Changes', about.way === 'signed' && `Signed by two people. Owner: ${about.owner}`],
            ['Skills', about.skills.join(', ') || 'None yet'],
          ]}
        />
        <Muted size="xs">{about.means}</Muted>
      </div>
      {replaces && (
        <Muted size="xs">
          It is not a first invitation. Ask someone you know there, in person or by phone. Then join
          in a terminal with mesa library join.
        </Muted>
      )}
      {error && (
        <p role="alert" className="break-words text-sm text-destructive">
          {error.message}
        </p>
      )}
    </ActionDialog>
  );
}
