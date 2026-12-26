import type { CodeAccount } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SignOut } from './SignOut';

/** The accounts a machine is signed in to at one host. */
export function CodeAccounts(props: {
  accounts: Pick<CodeAccount, 'name' | 'ended' | 'made'>[];
  /** Signs in again to one that has ended; none while a sign-in goes on. */
  onAgain: (() => void) | undefined;
  onOut: (account: string) => Promise<string | undefined>;
}) {
  const { accounts, onAgain, onOut } = props;
  return (
    <ul aria-label="Accounts">
      {accounts.map(({ name, ended, made }) => (
        <li key={name} className="flex min-h-8 flex-wrap items-center gap-x-3 text-sm">
          <span className="min-w-0 flex-1 truncate">{name}</span>
          {ended && <span className="text-xs">The sign-in has ended.</span>}
          {ended && onAgain && (
            <Button
              size="sm"
              variant="outline"
              aria-label={`Sign in again as ${name}`}
              onClick={onAgain}
            >
              Sign in again
            </Button>
          )}
          {made ? (
            <SignOut of={name} onOut={() => onOut(name)} />
          ) : (
            <Muted size="xs">Signed in by hand there</Muted>
          )}
        </li>
      ))}
    </ul>
  );
}
