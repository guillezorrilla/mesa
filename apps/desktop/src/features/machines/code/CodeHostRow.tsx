import type { CodeHost } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { Fragment, useActionState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { RemoteCommand } from '../signIn/RemoteCommand';
import { SignInAsks } from '../signIn/SignInAsks';
import { BUSY, reasonOf } from '../signIn/signInWords';
import { useSignIn } from '../signIn/useSignIn';
import { CodeProjects } from './CodeProjects';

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
  /** Signs it out, and says why when it could not. */
  onOut: () => Promise<string | undefined>;
}) {
  const { machine, host } = props;
  const terms = host.installed ? [] : host.terms;
  const { state, start, give } = useSignIn(
    (machines) => machines.signInCode(machine, host.id, terms.length > 0),
    props.onDone,
  );
  const [failed, signOut, leaving] = useActionState(() => props.onOut(), undefined);
  const done = host.state === 'signed-in';
  const resting = state.at === 'idle' || state.at === 'failed';
  const busy = BUSY[state.at];
  /** There is an account to leave, whether or not all of it works. */
  const account = resting && ['signed-in', 'ended', 'unfinished'].includes(host.state);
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
            <span className="truncate">Signed in{host.account && ` as ${host.account}`}</span>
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
              Two steps: you sign in to Atlassian, which covers Jira and Confluence too, and then
              make one token for Bitbucket.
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
      {!done && <SignInAsks state={state} onGive={give} />}
      {!done && busy && <Working>{busy}</Working>}
      {!done && state.at === 'failed' && (
        <>
          <ErrorLine>{reasonOf(state.reason)}</ErrorLine>
          {state.reason !== 'checksum' && (
            <>
              <Muted>
                Try again. Or run this in Terminal on this Mac, and then sign in here, which does
                the rest:
              </Muted>
              <RemoteCommand
                machine={machine}
                terminal={props.terminal}
                commands={[state.reason === 'install' ? host.install : host.command]}
              />
            </>
          )}
        </>
      )}
      <CodeProjects host={host} machine={machine} />
      {account && (
        <form action={signOut} className="flex items-center gap-3 text-xs">
          <ExternalLink href={host.manage}>Limit or take back the access</ExternalLink>
          <Button
            type="submit"
            size="sm"
            variant="ghost"
            disabled={leaving}
            aria-label={`Sign out of ${host.name}`}
          >
            {leaving ? 'Signing out' : 'Sign out'}
          </Button>
        </form>
      )}
      <ErrorLine>{failed}</ErrorLine>
    </li>
  );
}
