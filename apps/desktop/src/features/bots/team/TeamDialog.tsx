import type { ProjectRow } from '@mesa/core';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { said } from '@/components/status/Toast';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import type { Bots } from '../useBots';
import { roleLabel, TeamMemberRow } from './TeamMemberRow';
import { useNewTeam } from './useNewTeam';

/** Makes a few bots that hand work to each other, and their group, in one step. */
export function TeamDialog(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
  project?: string;
}) {
  const { bots } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const [refused, setRefused] = useState<string>();
  const form = useNewTeam(props);
  const { team, plan } = form;
  const members = plan?.members.filter(({ role }) => !team.without.includes(role)) ?? [];
  const expected = plan?.expectedUsdPerWeek;
  const create = () =>
    act(async () => {
      setRefused(undefined);
      const made = await call('bots.teamCreate', team);
      if (!made.ok) {
        setRefused(made.error.message);
        return undefined;
      }
      await bots.refresh();
      bots.closeDialog();
      if (made.data.id) bots.openView({ kind: 'bot-group', id: made.data.id });
      return said(`Made ${team.name}`, made.data);
    });
  return (
    <ActionDialog
      testId="team-dialog"
      size="large"
      title="New team"
      description="Bots that hand work to each other, with one chat for all of them. Nothing starts until you ask, and only you merge."
      error={form.problem ?? refused}
      submit={{ label: 'Create team', testId: 'create-team', disabled: acting || !form.ready }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() => void create()}
    >
      <SegmentedControl
        label="Team"
        wide
        options={[
          ['dev', 'Dev team'],
          ['small', 'Small team'],
        ]}
        value={team.kind}
        onChange={form.setKind}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="space-y-2">
          <Label htmlFor="team-name">Name</Label>
          <Input
            id="team-name"
            maxLength={40}
            value={form.name}
            onChange={({ target }) => form.setName(target.value)}
          />
        </div>
        <div className="space-y-2">
          <Label htmlFor="team-project">Project</Label>
          <ProjectField
            id="team-project"
            framed
            projects={props.projects}
            value={team.project}
            onChange={form.setProject}
          />
        </div>
      </div>
      <section aria-label="Bots">
        {members.length === 0 && <Working>Working out the team</Working>}
        <ul className="divide-y">
          {members.map((member) => (
            <TeamMemberRow
              key={member.role}
              member={member}
              typed={form.names[member.role]}
              onRename={(name) => form.rename(member.role, name)}
              onRemove={
                member.role === 'lead' || members.length <= 2
                  ? undefined
                  : () => form.leaveOut(member.role)
              }
            />
          ))}
        </ul>
        {team.without.length > 0 && (
          <div className="flex flex-wrap gap-1.5 pt-1">
            {team.without.map((role) => (
              <Button
                key={role}
                type="button"
                variant="ghost"
                size="xs"
                onClick={() => form.putBack(role)}
              >
                <Plus aria-hidden /> {roleLabel(role)}
              </Button>
            ))}
          </div>
        )}
      </section>
      <div className="space-y-2">
        <Label htmlFor="team-budget">Budget a week, in dollars</Label>
        <div className="flex flex-wrap items-center gap-3">
          <Input
            id="team-budget"
            type="number"
            min={0}
            step="any"
            className="w-28"
            value={form.dollars}
            onChange={({ target }) => form.setDollars(target.value)}
          />
          <SegmentedControl
            label="How the budget is used"
            options={[
              ['shared', 'Shared by all'],
              ['split', 'Split evenly'],
            ]}
            value={team.shared ? 'shared' : 'split'}
            onChange={(how) => form.setShared(how === 'shared')}
          />
        </div>
        <Muted size="xs">
          {team.budget === 0
            ? 'No limit. '
            : 'Once it is spent, they start nothing by themselves until the week has passed. '}
          {expected
            ? `Going by your other bots on the same models, this team costs about $${expected.toFixed(2)} a week.`
            : 'What it will cost is not known until it has worked.'}
        </Muted>
      </div>
    </ActionDialog>
  );
}
