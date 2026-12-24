import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { RowGroup } from '../dialog/RowGroup';
import { MoveRow } from '../move/MoveRow';
import { LookAgain } from '../setup/LookAgain';
import { CodeHostRow } from './CodeHostRow';
import { CodeProjects } from './CodeProjects';
import { CommitNameForm } from './CommitNameForm';
import { useCode } from './useCode';

/** Connect your code: a machine's own sign-in to each host its projects use (ADR-0057). */
export function CodePage(props: {
  name: string;
  /** The address of a project that is not there yet. */
  also?: string | undefined;
  /** The button that goes on, once nothing is left to do here. */
  next: string;
  onNext: () => void;
}) {
  const { name } = props;
  const { code, error, looking, look, signOut, choose, nameCommits } = useCode(name, props.also);
  const hosts = code?.hosts ?? [];
  const left = hosts.some(({ id, state }) => id && state !== 'signed-in');
  const named = code?.identity.name && code.identity.email;
  return (
    <MachinePage
      title="Connect your code"
      line={`${name} gets a sign-in of its own. Nothing of this Mac's sign-ins or keys goes there.`}
      foot={
        <div className="flex justify-end gap-2">
          {code && (
            <Button variant="ghost" disabled={looking} onClick={() => void look()}>
              {looking ? 'Checking' : 'Check again'}
            </Button>
          )}
          <Button variant={!code || left ? 'outline' : 'default'} onClick={props.onNext}>
            {!code || left ? 'Skip for now' : props.next}
          </Button>
        </div>
      }
    >
      <LookAgain error={error} looking={looking} onLook={() => void look()} />
      {!code && !error && <Working>Trying each project of {name}.</Working>}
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
                  onChoose={choose}
                />
              ) : (
                <li key={host.host} className="space-y-2 px-4 py-3">
                  <p className="break-words font-medium text-sm">{host.name}</p>
                  <CodeProjects host={host} machine={name} />
                </li>
              ),
            )}
          </ul>
          <Muted size="xs">Whoever can sign in to {name} can use these accounts from there.</Muted>
        </>
      )}
      {code && code.waits.length > 0 && (
        <RowGroup title="These cannot do their work yet">
          {code.waits.map((each) => (
            <MoveRow
              key={`${each.kind}:${each.name}`}
              title={each.name}
              line={`${each.kind === 'bot' ? 'A bot' : 'An automation'} on ${each.project}, which needs ${each.host}`}
            />
          ))}
        </RowGroup>
      )}
      {code && !named && (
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
