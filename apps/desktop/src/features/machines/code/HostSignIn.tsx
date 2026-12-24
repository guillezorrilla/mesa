import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { RemoteCommand } from '../signIn/RemoteCommand';
import { SignInAsks } from '../signIn/SignInAsks';
import { BUSY, reasonOf } from '../signIn/signInWords';
import type { SignInState } from '../signIn/useSignIn';

/** What a running sign-in to a host asks and says, and why it failed. */
export function HostSignIn(props: {
  state: SignInState;
  onGive: (text: string) => void;
  machine: string;
  terminal: string;
  /** What does it by hand there, after a failure for which that helps. */
  byHand?: { command: string; install: string } | undefined;
}) {
  const { state, byHand } = props;
  const busy = BUSY[state.at];
  return (
    <>
      <SignInAsks state={state} onGive={props.onGive} />
      {busy && <Working>{busy}</Working>}
      {state.at === 'failed' && <ErrorLine>{reasonOf(state.reason)}</ErrorLine>}
      {state.at === 'failed' && byHand && state.reason !== 'checksum' && (
        <>
          <Muted>
            Try again. Or run this in Terminal on this Mac, and then sign in here, which does the
            rest:
          </Muted>
          <RemoteCommand
            machine={props.machine}
            terminal={props.terminal}
            commands={[state.reason === 'install' ? byHand.install : byHand.command]}
          />
        </>
      )}
    </>
  );
}
