import type { CodeHost } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { Fragment } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useSignIn } from '../signIn/useSignIn';
import { CodeAccounts } from './CodeAccounts';
import { CodeProjects } from './CodeProjects';
import { HostSignIn } from './HostSignIn';
import { SignOut } from './SignOut';

type Known = Exclude<CodeHost, { id: null }>;

const LINES: Partial<Record<Known['state'], string>> = {
  ended: 'The sign-in has ended.',
  unfinished: 'The sign-in is not finished.',
  unknown: 'It did not say whether it is signed in.',
};

/** One host's sign-in on a machine: its program runs there, and the browser is this Mac's. */
export function CodeHostRow(props: {
  machine: string;
  /** What opens a terminal on the machine. */
  terminal: string;
  host: Known;
  /** Reads the machine again, and ends once it did. */
  onDone: () => Promise<unknown>;
  /** Signs it out, of one account where there are more, and says why when it could not. */
  onOut: (account?: string) => Promise<string | undefined>;
  /** Has a project use an account, and says why when it cannot. */
  onChoose: (project: string, account: string) => Promise<string | undefined>;
}) {
  const { machine, terminal, host } = props;
  const terms = host.installed ? [] : host.terms;
  const { state, start, give } = useSignIn(
    (machines) => machines.signInCode(machine, host.id, terms.length > 0, false),
    props.onDone,
  );
  /** For one signed in to: another GitHub account, or Atlassian beside Bitbucket. */
  const more = useSignIn(
    (machines) => machines.signInCode(machine, host.id, false, true),
    props.onDone,
  );
  const done = host.state === 'signed-in';
  const resting = state.at === 'idle' || state.at === 'failed';
  const moreRests = more.state.at === 'idle' || more.state.at === 'failed';
  const several = host.accounts.length > 1 ? host.accounts : undefined;
  const onAdd = done && host.id === 'github' && moreRests ? more.start : undefined;
  /** There is an account to leave, whether or not all of it works. */
  const account = resting && moreRests && ['signed-in', 'ended', 'unfinished'].includes(host.state);
  const label = terms.length
    ? 'Agree and sign in'
    : state.at === 'failed'
      ? 'Try again'
      : host.state === 'ended'
        ? 'Sign in again'
        : 'Sign in';
  return (
    <li className="space-y-2 px-4 py-3">
      <div className="flex min-h-8 items-center justify-between gap-3">
        <p className="font-medium text-sm">{host.name}</p>
        {done && (
          <p className="flex min-w-0 items-center gap-1.5 text-sm text-state-idle">
            <CircleCheck aria-hidden className="size-4 shrink-0" />
            <span className="truncate">
              Signed in{!several && host.account && ` as ${host.account}`}
            </span>
          </p>
        )}
        {!done && resting && (
          <Button size="sm" aria-label={`${label} to ${host.name}`} onClick={start}>
            {label}
          </Button>
        )}
      </div>
      {!done && resting && (
        <>
          {LINES[host.state] && <p className="text-sm">{LINES[host.state]}</p>}
          {host.id === 'bitbucket' && (
            <Muted size="xs">
              You make one token and paste it here with your email. It is for git and pull requests.
            </Muted>
          )}
          {terms.length > 0 && (
            <Muted size="xs">
              It needs Atlassian's own program, twg. By pressing the button you agree to its{' '}
              {terms.map(({ name, url }, index) => (
                <Fragment key={url}>
                  {index > 0 && ' and '}
                  <ExternalLink href={url}>{name}</ExternalLink>
                </Fragment>
              ))}
              .
            </Muted>
          )}
        </>
      )}
      {!done && (
        <HostSignIn
          state={state}
          onGive={give}
          machine={machine}
          terminal={terminal}
          byHand={host}
        />
      )}
      {done && several && (
        <CodeAccounts
          machine={machine}
          accounts={several}
          onAdd={onAdd}
          onOut={(name) => props.onOut(name)}
        />
      )}
      <CodeProjects
        host={host}
        machine={machine}
        accounts={several}
        onChoose={props.onChoose}
        onAdd={onAdd}
      />
      {done && host.extra === false && (
        <div className="flex items-center justify-between gap-3">
          <Muted size="xs">
            Optional: a sign-in to Atlassian adds Jira, Confluence, and twg typed by you or an
            agent.
          </Muted>
          {moreRests && (
            <Button
              size="sm"
              variant="outline"
              className="shrink-0"
              aria-label="Sign in to Atlassian"
              onClick={more.start}
            >
              Sign in
            </Button>
          )}
        </div>
      )}
      {done && host.extra && (
        <Muted size="xs">
          Signed in to Atlassian too, for Jira, Confluence, and twg typed by you or an agent.
        </Muted>
      )}
      {done && (
        <HostSignIn state={more.state} onGive={more.give} machine={machine} terminal={terminal} />
      )}
      {account && (
        <div className="flex flex-wrap items-center gap-3 text-xs">
          <ExternalLink href={host.manage}>Limit or take back the access</ExternalLink>
          {!several && <SignOut of={host.name} onOut={() => props.onOut()} />}
          {onAdd && (
            <Button size="sm" variant="ghost" onClick={onAdd}>
              Add another account
            </Button>
          )}
        </div>
      )}
    </li>
  );
}
