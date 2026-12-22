import type { MovePlan } from '@mesa/core';
import { FolderOpen } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { usePlatform } from '@/lib/MesaRoot';
import { ProfileName } from './ProfileName';

/** The vault a target gets when it has none of its own: where it is made, and what goes into it. */
export function VaultChoice(props: {
  plan: MovePlan;
  /** What the person typed; undefined for the place Mesa suggests. */
  vault: string | undefined;
  /** What is wrong with it. */
  problem: string | undefined;
  onVault: (vault: string) => void;
  whole: boolean;
  onWhole: (whole: boolean) => void;
}) {
  const { to, from, company } = props.plan;
  const { pickFolder } = usePlatform();
  const vault = props.vault ?? to.vault;
  const name = <ProfileName name={to.profile} />;
  return (
    <fieldset className="space-y-3" data-testid="move-vault-choice">
      <div className="space-y-2">
        <Label htmlFor="move-vault">New vault</Label>
        <div className="flex gap-2">
          <Input
            id="move-vault"
            className="font-mono text-xs"
            value={vault}
            title={vault}
            aria-invalid={Boolean(props.problem)}
            aria-describedby="move-vault-why"
            onChange={(event) => props.onVault(event.target.value)}
          />
          <Button
            type="button"
            variant="outline"
            size="icon"
            aria-label="Choose where the vault goes"
            title="Choose where the vault goes"
            onClick={async () => {
              const folder = await pickFolder();
              if (folder) props.onVault(`${folder}/${vault.split('/').pop() || 'Mesa'}`);
            }}
          >
            <FolderOpen aria-hidden />
          </Button>
        </div>
        {props.problem && (
          <p role="alert" className="text-xs text-destructive">
            {props.problem}
          </p>
        )}
        <Muted size="xs" id="move-vault-why" className="leading-5">
          {to.vaultFor === 'shared' ? (
            <>
              {name} uses the vault of <ProfileName name={to.sharesWith ?? from} /> now. Each
              profile has its own, so it gets a new one.
            </>
          ) : (
            <>Each profile has a vault of its own. This one is made for {name}.</>
          )}
        </Muted>
      </div>
      <RadioGroup
        aria-label="What goes into the new vault"
        value={props.whole ? 'whole' : 'chosen'}
        onValueChange={(value) => props.onWhole(value === 'whole')}
      >
        <div className="flex items-start gap-2">
          <RadioGroupItem id="move-vault-chosen" value="chosen" className="mt-0.5" />
          <Label htmlFor="move-vault-chosen" className="font-normal leading-5">
            Only the notes of the chosen projects
          </Label>
        </div>
        <div className="flex items-start gap-2">
          <RadioGroupItem id="move-vault-whole" value="whole" className="mt-0.5" />
          <Label htmlFor="move-vault-whole" className="grid gap-0.5 font-normal leading-5">
            Copy everything
            <span className="text-xs text-muted-foreground">
              The whole vault, with personal notes and those of other projects. The old vault always
              stays as it is.
            </span>
            {company.sends && (
              <span data-testid="move-vault-company" className="text-xs text-state-waiting">
                Your company collects from {name}. Your personal notes would go into a work profile.
              </span>
            )}
          </Label>
        </div>
      </RadioGroup>
    </fieldset>
  );
}
