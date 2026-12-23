import type { SignInStatus } from '@mesa/core';
import { Copy, Lock } from 'lucide-react';
import { useState } from 'react';
import { WorkspaceBar } from '@/components/status/WorkspaceBar';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { Company } from './company';
import { providerName, type SignIn } from './useSignIn';

const RUNNING = 'What is running keeps running.';

/** What the bar says of a sign-in that does not hold, and whether to sign in again mends it. */
function lockedWords(
  status: SignInStatus,
  company: Company,
): { title: string; text: string; detail?: string | null; signIn?: boolean } {
  switch (status.locked?.reason) {
    case 'grace_over': {
      const { lastError } = status;
      const online = !!lastError && lastError !== 'offline';
      return {
        title: `${online ? 'Have your sign-in checked' : 'Go online'} to start a session.`,
        text: `Mesa has to check your ${company.name} sign-in. ${RUNNING}`,
        // Online already, so going online is not what mends it.
        detail:
          lastError === 'invalid_client'
            ? 'The provider does not accept this version of Mesa. Update Mesa, or ask your IT team.'
            : online
              ? `The last check did not work: ${lastError}`
              : null,
      };
    }
    case 'clock_moved_back':
      return {
        title: "Set this Mac's clock right to start a session.",
        text: `It was moved back, so Mesa cannot tell how old your ${company.name} sign-in is. ${RUNNING}`,
      };
    case 'keychain':
      return {
        title: 'Unlock your Keychain to start a session.',
        text: `Mesa keeps your ${company.name} sign-in there. ${RUNNING}`,
      };
    case 'company':
      return {
        title: 'Sign in with your work account to start a session.',
        text: `The account you used is not one of ${company.name}. ${RUNNING}`,
        signIn: true,
      };
    default:
      return {
        title: 'Sign in to start a session.',
        text: `${company.title} asks for it on this Mac. ${RUNNING}`,
        signIn: true,
      };
  }
}

/**
 * Over the workspace while the company asks for a sign-in and there is none that holds (ADR-0046),
 * and while one waits for the browser. The window stays: only what is new does not start.
 */
export function SignInBar({ signIn, company }: { signIn: SignIn; company: Company | undefined }) {
  const { clipboard } = usePlatform();
  const [copied, setCopied] = useState<string>();
  const { status } = signIn;
  if (!status?.provider || !company) return null;
  const bar = { label: 'Company sign-in', testId: 'sign-in-bar', icon: Lock };
  if (signIn.waiting) {
    const url = status.waiting?.url;
    return (
      <WorkspaceBar
        {...bar}
        title="Go to your browser to sign in."
        text={`Mesa continues by itself. ${RUNNING}`}
      >
        <Button
          size="sm"
          variant="outline"
          disabled={!url}
          onClick={() => url && void clipboard.write(url).then(() => setCopied(url))}
        >
          <Copy aria-hidden /> {url && copied === url ? 'Copied' : 'Copy sign-in link'}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => void signIn.cancel()}>
          Cancel
        </Button>
      </WorkspaceBar>
    );
  }
  if (!signIn.locked) return null;
  if (status.problem)
    return (
      <WorkspaceBar
        {...bar}
        title="Ask your IT team to fix the sign-in."
        text={`Nobody can sign in with ${company.name} on this Mac. ${RUNNING}`}
        detail={status.problem}
      />
    );
  const { signIn: again, ...words } = lockedWords(status, company);
  return (
    <WorkspaceBar {...bar} {...words}>
      {again ? (
        <Button size="sm" onClick={() => void signIn.start()}>
          Sign in with {providerName(status.provider)}
        </Button>
      ) : (
        <Button size="sm" disabled={signIn.busy} onClick={() => void signIn.check()}>
          Check again
        </Button>
      )}
    </WorkspaceBar>
  );
}
