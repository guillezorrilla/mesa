import type { CodeHost } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { Fragment } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useSignIn } from '../signIn/useSignIn';
import { CodeAccounts } from './CodeAccounts';
import { HostSignIn } from './HostSignIn';
import { UnreadProjects } from './UnreadProjects';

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
  const onAdd = done && host.id === 'github' && moreRests ? more.start : undefined;
  /** There is an account to leave, whether or not all of it works. */
  const left = resting && ['signed-in', 'ended', 'unfinished'].includes(host.state);
  const several = host.accounts.length > 1;
  const accounts = host.accounts.length
    ? host.accounts
    : [{ name: host.account ?? host.name, ended: false, made: true }];
  // Before the sign-in every project waits for it, which needs no word.
  const unread = done ? host.projects.filter(({ ok }) => !ok) : [];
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
          <p className="flex items-center gap-1.5 text-sm text-state-idle">
            <CircleCheck aria-hidden className="size-4 shrink-0" /> Signed in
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
            <Muted size="xs">You make one token in your browser and paste it here.</Muted>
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
      {left && (
        <CodeAccounts
          accounts={accounts}
          onAgain={onAdd}
          onOut={(account) => props.onOut(several ? account : undefined)}
        />
      )}
      <UnreadProjects
        host={host}
        machine={machine}
        projects={unread}
        onAdd={onAdd}
        onLook={() => void props.onDone()}
      />
      {onAdd && !unread.some(({ why }) => why === 'no-access') && (
        <Button size="sm" variant="outline" onClick={onAdd}>
          Add another account
        </Button>
      )}
      {done && host.extra !== null && moreRests && (
        <div className="flex min-h-8 items-center justify-between gap-3">
          <Muted size="xs">
            {host.extra
              ? 'Jira and Confluence are signed in too.'
              : 'Jira and Confluence need one more sign-in. You can skip it.'}
          </Muted>
          {!host.extra && (
            <Button
              size="sm"
              variant="ghost"
              className="-mr-3 shrink-0"
              aria-label="Sign in to Jira and Confluence"
              onClick={more.start}
            >
              Sign in
            </Button>
          )}
        </div>
      )}
      {done && (
        <HostSignIn state={more.state} onGive={more.give} machine={machine} terminal={terminal} />
      )}
    </li>
  );
}
