import type { ProjectRow, TeamMember } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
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
import { MODES } from '../edit/modes';
import type { Bots } from '../useBots';
import { TeamMemberRow } from './TeamMemberRow';
import { useNewTeam } from './useNewTeam';

/** What the bots may do unasked, and how many workers each may run at once. */
function freedom(members: readonly TeamMember[]) {
  const modes = new Set(members.map(({ permissionMode }) => permissionMode));
  const said = MODES.filter(([mode]) => modes.has(mode)).map(([, , line]) => line);
  const more = members.filter(({ maxWorkers = 1 }) => maxWorkers > 1);
  const workers = more.map(({ role, maxWorkers }) => `the ${role} up to ${maxWorkers}`);
  return `${said.join(' ')} Each can run one worker at a time${workers.length ? `, ${workers.join(', ')}` : ''}.`;
}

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
            general
            projects={props.projects}
            value={team.project}
            onChange={form.setProject}
          />
          {team.project === GENERAL_PROJECT && (
            <Muted size="xs">They can work on any of your projects. Each item names its own.</Muted>
          )}
        </div>
      </div>
      <section aria-label="Bots" className="space-y-2">
        {members.length === 0 ? (
          <Working>Working out the team</Working>
        ) : (
          <ul className="divide-y rounded-lg border bg-card/60">
            {members.map((member) => (
              <TeamMemberRow
                key={member.role}
                member={member}
                typed={form.names[member.role]}
                picked={form.picked[member.role]}
                onPick={(runsWith) => form.runOn(member.role, runsWith)}
                onRename={(name) => form.rename(member.role, name)}
                onRemove={
                  member.role === 'lead' || members.length <= 2
                    ? undefined
                    : () => form.leaveOut(member.role)
                }
              />
            ))}
          </ul>
        )}
        {team.without.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {team.without.map((role) => (
              <Button
                key={role}
                type="button"
                variant="outline"
                size="sm"
                onClick={() => form.putBack(role)}
              >
                <Plus aria-hidden /> Add {role}
              </Button>
            ))}
          </div>
        )}
        {members.length > 0 && <Muted size="xs">{freedom(members)}</Muted>}
      </section>
      <div className="space-y-2">
        <h3 className="font-medium text-sm">Weekly budget</h3>
        <div className="flex flex-wrap items-center gap-3">
          <SegmentedControl
            label="Weekly budget"
            options={[
              ['none', 'No limit'],
              ['shared', 'Shared by all'],
              ['split', 'Split evenly'],
            ]}
            value={form.limit}
            onChange={form.setLimit}
          />
          {form.limit !== 'none' && (
            <span className="flex items-center gap-1.5 text-muted-foreground text-sm">
              $
              <Input
                id="team-budget"
                aria-label="Dollars a week"
                type="number"
                min={0}
                step="any"
                className="w-24"
                value={form.dollars}
                onChange={({ target }) => form.setDollars(target.value)}
              />
              a week
            </span>
          )}
        </div>
        <Muted size="xs">
          {form.limit === 'none'
            ? 'Nothing holds back what they spend. You can set a budget later in the team settings. '
            : team.budget > 0
              ? 'Once it is spent, they start nothing by themselves until the week has passed. '
              : 'Type an amount, or choose No limit. '}
          {expected
            ? `Going by your other bots on the same models, this team costs about $${expected.toFixed(2)} a week.`
            : 'What it will cost is not known until it has worked.'}
        </Muted>
      </div>
    </ActionDialog>
  );
}
