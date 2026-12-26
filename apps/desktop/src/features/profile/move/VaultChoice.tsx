import type { MovePlan } from '@mesa/core';
import { FolderOpen } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { ProfileName } from './ProfileName';
import type { MoveDraft } from './useMoveDraft';

/** The end of a path, enough to know the folder by: "Documents/Mesa-work". */
const place = (path: string) => path.split('/').filter(Boolean).slice(-2).join('/');

/** The new vault of a target that has none of its own: which notes go into it, and where it is. */
export function VaultChoice({ plan, draft }: { plan: MovePlan; draft: MoveDraft }) {
  const { to, from, company } = plan;
  const { pickFolder } = usePlatform();
  const [changing, setChanging] = useState(false);
  const vault = draft.vault ?? to.vault;
  const name = <ProfileName name={to.profile} />;
  return (
    <section className="space-y-2" aria-label="Notes" data-testid="move-vault-choice">
      <h3 className="text-sm font-medium leading-none">Notes</h3>
      <SegmentedControl
        wide
        label="Which notes go"
        value={draft.whole ? 'whole' : 'chosen'}
        options={[
          ['chosen', 'Only these projects'],
          ['whole', 'Copy everything'],
        ]}
        onChange={(value) => draft.setWhole(value === 'whole')}
      />
      {draft.whole && (
        <p className="text-xs leading-5" data-testid="move-vault-whole">
          Every note is copied, personal ones too. Your old vault stays as it is.
          {company.sends && (
            <span data-testid="move-vault-company" className="block text-state-waiting">
              {name} is a work profile. Your personal notes would be kept there.
            </span>
          )}
        </p>
      )}
      {changing ? (
        <div className="flex gap-2">
          <Input
            id="move-vault"
            autoFocus
            aria-label="Folder of the new vault"
            className="font-mono text-xs"
            value={vault}
            aria-invalid={Boolean(draft.vaultProblem)}
            onChange={(event) => draft.setVault(event.target.value)}
          />
          <Button
            type="button"
            variant="outline"
            size="icon"
            aria-label="Choose where the vault goes"
            title="Choose where the vault goes"
            onClick={async () => {
              const folder = await pickFolder();
              if (folder) draft.setVault(`${folder}/${vault.split('/').pop() || 'Mesa'}`);
            }}
          >
            <FolderOpen aria-hidden />
          </Button>
        </div>
      ) : (
        <Muted size="xs" className="leading-5">
          New vault:{' '}
          <span className="break-all text-foreground" title={vault} data-testid="move-vault-place">
            {place(vault)}
          </span>{' '}
          <button
            type="button"
            data-testid="move-vault-change"
            className="rounded underline underline-offset-2 hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            onClick={() => setChanging(true)}
          >
            Change
          </button>
          {to.vaultFor === 'shared' && (
            <span className="block">
              {to.sharesWith && to.sharesWith !== from ? (
                <>{name} used another profile's vault until now. That one is not changed.</>
              ) : (
                <>{name} used this profile's vault until now. This profile keeps that one.</>
              )}
            </span>
          )}
        </Muted>
      )}
      <ErrorLine className="text-xs">{draft.vaultProblem}</ErrorLine>
    </section>
  );
}
