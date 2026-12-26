import type { PrSetupRow } from '@mesa/core';
import { SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { Spinner } from '@/components/status/Spinner';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

/**
 * A project with no origin: put it on GitHub in a terminal, as the account the person picks of
 * those gh is signed in to (the active one first), without switching gh's active account.
 */
export function NoOriginPanel(props: {
  row: PrSetupRow;
  checking: boolean;
  onRun: (command: string) => void;
  onCheck: () => void;
}) {
  const accounts = props.row.accounts ?? [];
  const active = accounts.find((account) => account.active) ?? accounts[0];
  const [login, setLogin] = useState(active?.login);
  const chosen = accounts.find((account) => account.login === login);
  const command = chosen?.create ?? props.row.create;
  return (
    <section data-testid="pr-setup-no-origin" className="max-w-2xl space-y-5">
      <PageHeader title={`Put ${props.row.project} on GitHub or Bitbucket`} />
      <Muted>
        This project is only on this Mac: its folder has no <code>origin</code>.
      </Muted>
      <Muted>
        For GitHub, the button opens a terminal that{' '}
        {chosen ? '' : 'installs gh and signs you in if needed, '}asks for a name and who can see
        it, then pushes the project; choose "Push an existing local repository".
      </Muted>
      <Muted>
        For Bitbucket, create the repository there and add it as <code>origin</code>.
      </Muted>
      {accounts.length > 0 && (
        <div className="flex items-center gap-3">
          <Label htmlFor="github-account" className="shrink-0">
            GitHub account
          </Label>
          <NativeSelect
            id="github-account"
            size="sm"
            value={login}
            onChange={(event) => setLogin(event.target.value)}
          >
            {accounts.map((account) => (
              <NativeSelectOption key={account.login} value={account.login}>
                {account.active ? `${account.login} (active in gh)` : account.login}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          <Muted size="xs">The repository is created under {login}.</Muted>
        </div>
      )}
      <div className="flex justify-end gap-2">
        <Button variant="outline" disabled={props.checking} onClick={props.onCheck}>
          {props.checking && <Spinner />}
          Check again
        </Button>
        <Button disabled={!command} onClick={() => command && props.onRun(command)}>
          <SquareTerminal aria-hidden />
          Put it on GitHub
        </Button>
      </div>
    </section>
  );
}
