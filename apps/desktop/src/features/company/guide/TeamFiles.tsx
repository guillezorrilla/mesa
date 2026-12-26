import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { GuideField } from './GuideField';
import type { Wrong } from './useCompanyGuide';

/** A file of its own for a team, which starts as everyone's. */
export function TeamFiles(props: {
  setup: CompanySetup;
  team?: string;
  onTeam: (team: string | undefined) => void;
  onRemoved: () => Promise<unknown>;
}) {
  const { setup, team, onTeam } = props;
  const { teams } = setup;
  const call = useCall();
  const { acting, act } = useAct();
  const [removing, setRemoving] = useState<string>();
  const [name, setName] = useState('');
  const [wrong, setWrong] = useState<Wrong>();
  if (team)
    return (
      <div>
        <Button type="button" size="sm" variant="outline" onClick={() => onTeam(undefined)}>
          Go to everyone's file
        </Button>
      </div>
    );
  const make = () =>
    act(async () => {
      const made = await call('company.team', { team: name.trim() });
      if (made.ok) onTeam(name.trim());
      else setWrong({ message: made.error.message, field: 'team' });
      return undefined;
    });
  const remove = (each: string) =>
    act(async () => {
      const left = await call('company.team.remove', { team: each });
      setRemoving(undefined);
      if (left.ok) await props.onRemoved();
      else setWrong({ message: left.error.message, field: 'team' });
      return undefined;
    });
  return (
    <FoldGroup name="Does a team need other rules?" folded={teams.length === 0}>
      <div className="grid gap-3">
        <Muted size="xs">
          It gets a file of its own, which starts as this one. Give each Mac one of them.
        </Muted>
        {teams.map((each) => (
          <div key={each} className="flex items-center gap-2 text-sm">
            <span className="flex-1">{each}</span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => setRemoving(each)}
            >
              Remove
            </Button>
            <Button type="button" size="sm" variant="outline" onClick={() => onTeam(each)}>
              Open
            </Button>
          </div>
        ))}
        <form
          className="flex items-end gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            void make();
          }}
        >
          <div className="flex-1">
            <GuideField
              field="team"
              label="Team"
              placeholder="design"
              value={name}
              onValue={(value) => {
                setName(value);
                setWrong(undefined);
              }}
              wrong={wrong}
            />
          </div>
          <Button
            type="submit"
            variant="outline"
            data-testid="company-team-make"
            disabled={acting || !name.trim()}
          >
            Make its file
          </Button>
        </form>
        {removing && (
          <ActionDialog
            testId="company-team-remove"
            title={`Remove the setup of ${removing}?`}
            description="A file you uploaded for it stays in force until you remove it there."
            submit={{
              label: 'Remove',
              testId: 'company-team-remove-yes',
              disabled: acting,
              variant: 'destructive',
            }}
            onSubmit={() => void remove(removing)}
            onCancel={() => setRemoving(undefined)}
          />
        )}
      </div>
    </FoldGroup>
  );
}
