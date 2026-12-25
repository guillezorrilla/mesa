import { use } from 'react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { HoldContext } from '../dialog/useHold';
import { LookAgain } from '../setup/LookAgain';
import { CodeHostRow } from './CodeHostRow';
import { CommitNameForm } from './CommitNameForm';
import { asksName, isConnected, unreadOf } from './codeWords';
import { UnreadProjects } from './UnreadProjects';
import { useCode } from './useCode';

/** Connect your code: a machine's own sign-in to each host its projects use (ADR-0057). */
export function CodePage(props: {
  name: string;
  /** The address of a project that is not there yet. */
  also?: string | undefined;
  /** The button that goes on, once an account is connected. */
  next: string;
  onNext: () => void;
  /** Goes on by itself when all was connected before. */
  skips?: boolean;
}) {
  const { name, onNext } = props;
  const { first } = use(HoldContext);
  const { code, error, looking, look, signOut, nameCommits } = useCode(
    name,
    props.also,
    (read) => props.skips && isConnected(read) && onNext(),
  );
  const hosts = code?.hosts ?? [];
  const connects = hosts.some(({ id }) => id);
  const connected = hosts.some(({ state }) => state === 'signed-in');
  const goesOn = code && (connected || !connects);
  const unread = unreadOf(hosts).length;
  return (
    <MachinePage
      title="Connect your code"
      line={`${name} gets a sign-in of its own. Nothing of this Mac's sign-ins or keys goes there.`}
      foot={
        <div className="flex items-center justify-end gap-3">
          {connected && unread > 0 && (
            <Muted size="xs" role="status">
              {unread === 1
                ? '1 project cannot reach its code yet'
                : `${unread} projects cannot reach their code yet`}
            </Muted>
          )}
          <Button variant={goesOn ? 'default' : 'outline'} onClick={() => first(onNext)}>
            {goesOn ? props.next : 'Skip for now'}
          </Button>
        </div>
      }
    >
      <LookAgain error={error} looking={looking} onLook={() => void look()} />
      {!code && !error && <Working>Looking at the projects of {name}.</Working>}
      {code && hosts.length === 0 && (
        <Muted>
          No project on {name} has its code at a host, so there is nothing to sign in to.
        </Muted>
      )}
      {code && hosts.length > 0 && (
        <>
          <ul className="divide-y overflow-hidden rounded-lg border">
            {hosts.map((host) =>
              host.id ? (
                <CodeHostRow
                  // Signed in or out, the row starts anew: what a sign-in said before is over.
                  key={JSON.stringify([
                    host.id,
                    host.state === 'signed-in',
                    host.extra,
                    host.accounts.map(({ name, ended }) => [name, ended]),
                  ])}
                  machine={name}
                  terminal={code.terminal}
                  host={host}
                  onDone={look}
                  onOut={(account) => signOut(host.id, account)}
                />
              ) : (
                <li key={host.host} className="space-y-2 px-4 py-3">
                  <p className="break-words font-medium text-sm">{host.name}</p>
                  <UnreadProjects
                    host={host}
                    machine={name}
                    projects={unreadOf([host])}
                    onLook={() => void look()}
                  />
                </li>
              ),
            )}
          </ul>
          <Muted size="xs">Whoever can sign in to {name} can use these accounts from there.</Muted>
        </>
      )}
      {code && asksName(code) && (
        <CommitNameForm
          machine={name}
          there={code.identity}
          here={code.identityHere}
          onSet={nameCommits}
        />
      )}
    </MachinePage>
  );
}
