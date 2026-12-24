import type { CodeAccount } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Command } from '../Command';
import { SignOut } from './SignOut';

/** The GitHub accounts of a machine that has more than one. */
export function CodeAccounts(props: {
  machine: string;
  accounts: CodeAccount[];
  /** Signs in to one more, or to one that has ended; none while that goes on. */
  onAdd: (() => void) | undefined;
  onOut: (account: string) => Promise<string | undefined>;
}) {
  const { machine, accounts, onAdd } = props;
  const active = accounts.find((each) => each.active)?.name;
  const other = accounts.find((each) => !each.active)?.name;
  return (
    <div className="space-y-2">
      <ul aria-label="Accounts">
        {accounts.map(({ name, ended, made }) => (
          <li key={name} className="flex min-h-8 flex-wrap items-center gap-x-3 text-sm">
            <span className="min-w-0 flex-1 truncate">{name}</span>
            {ended && <span className="text-xs">The sign-in has ended.</span>}
            {ended && onAdd && (
              <Button
                size="sm"
                variant="outline"
                aria-label={`Sign in again as ${name}`}
                onClick={onAdd}
              >
                Sign in again
              </Button>
            )}
            {made ? (
              <SignOut of={name} onOut={() => props.onOut(name)} />
            ) : (
              <Muted size="xs">Signed in by hand there</Muted>
            )}
          </li>
        ))}
      </ul>
      {active && other && (
        <div className="space-y-1">
          <Muted size="xs">
            Git, and Mesa's pull requests, use each project's account. gh typed on {machine} uses{' '}
            {active}. For {other}, put this before the command:
          </Muted>
          <Command value={`GH_TOKEN=$(gh auth token --user ${other})`} />
        </div>
      )}
    </div>
  );
}
