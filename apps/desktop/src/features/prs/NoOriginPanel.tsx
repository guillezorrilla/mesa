import type { PrSetupRow } from '@mesa/core';
import { SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

/** Puts the project there from nothing: gh is installed and signed in first when it is not. */
const ON_GITHUB =
  'command -v gh >/dev/null || brew install gh && ' +
  '{ gh auth status >/dev/null 2>&1 || gh auth login --web; } && gh repo create';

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
  return (
    <section data-testid="pr-setup-no-origin" className="max-w-2xl space-y-5">
      <PageHeader title={`Put ${props.row.project} on GitHub or Bitbucket`} />
      <Muted>
        This project is only on this Mac: its folder has no <code>origin</code>. For GitHub, the
        button opens a terminal that {chosen ? '' : 'installs gh and signs you in if needed, '}asks
        for a name and who can see it, then pushes the project; choose "Push an existing local
        repository". For Bitbucket, create the repository there and add it as <code>origin</code>.
      </Muted>
      {accounts.length > 0 && (
        <div className="flex items-center gap-3">
          <Label htmlFor="github-account">GitHub account</Label>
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
      <div className="flex gap-2">
        <Button size="sm" onClick={() => props.onRun(chosen?.create ?? ON_GITHUB)}>
          <SquareTerminal aria-hidden />
          Put it on GitHub
        </Button>
        <Button size="sm" variant="outline" disabled={props.checking} onClick={props.onCheck}>
          Check again
        </Button>
      </div>
    </section>
  );
}
