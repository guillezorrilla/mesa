import type { BotGroup } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useOptional } from '@/lib/calls/useCommand';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** The fewest and the most bots of a group (rust/mesa-core/src/bots/groups/store.rs). */
const FEWEST = 2;
const MOST = 5;

/** Makes a group, or changes the one with `id`. */
export function GroupDialog({ bots, id }: { bots: Bots; id?: string }) {
  const groups = useOptional('bots.groups');
  const group = groups.data?.groups.find((each) => each.id === id);
  if (id && !group) return null;
  return <Fields key={id} bots={bots} group={group} onChanged={groups.refreshEverywhere} />;
}

function Fields(props: { bots: Bots; group?: BotGroup; onChanged: () => Promise<void> }) {
  const { bots, group } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const [members, setMembers] = useState<readonly string[]>(group?.members ?? []);
  const [picked, setLead] = useState(group?.lead ?? '');
  const [name, setName] = useState(group?.name ?? '');
  const [error, setError] = useState<string>();
  const [removing, setRemoving] = useState(false);
  /** A team goes whole unless the person keeps its bots. */
  const [botsToo, setBotsToo] = useState(group?.team ?? false);
  const lead = members.includes(picked) ? picked : (members[0] ?? '');
  const close = () => bots.closeDialog();

  const save = async (rules: string, budget: string) => {
    if (!group) {
      const made = await call('bots.groupCreate', { name, members, lead, rules });
      if (!made.ok) return made.error.message;
      bots.openView({ kind: 'bot-group', id: made.data.id });
      return undefined;
    }
    // The lead last: a new one is a member by then.
    const changes = [
      ['name', name, group.name],
      ['members', members.join(','), group.members.join(',')],
      ['rules', rules, group.rules ?? ''],
      ['budget', budget, String(group.budgetUsdPerWeek ?? 0)],
      ['lead', lead, group.lead ?? ''],
    ] as const;
    for (const [key, value, was] of changes) {
      if (value === was) continue;
      const set = await call('bots.groupSet', { id: group.id, key, value });
      if (!set.ok) return set.error.message;
    }
    return undefined;
  };

  if (removing && group)
    return (
      <ActionDialog
        testId="remove-group"
        title={`Remove ${group.name}?`}
        description={
          botsToo
            ? 'What was said in it is deleted, and its bots stop and go. Their memory notes stay in your vault.'
            : 'What was said in it is deleted and its turns stop. Its bots stay, with their memory.'
        }
        error={error}
        submit={{
          label: 'Remove',
          testId: 'confirm-remove-group',
          disabled: acting,
          variant: 'destructive',
        }}
        onCancel={() => setRemoving(false)}
        onSubmit={() =>
          void act(async () => {
            const removed = await call(botsToo ? 'bots.teamRemove' : 'bots.groupRemove', {
              id: group.id,
            });
            if (!removed.ok) {
              setError(removed.error.message);
              return undefined;
            }
            await Promise.all([props.onChanged(), bots.refresh()]);
            close();
            bots.openView({ kind: 'sessions' });
            const { warning } = removed.data;
            return warning ? { text: warning, tone: 'alert' } : undefined;
          })
        }
      >
        {group.team && (
          // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control
          <label className="flex items-center gap-2.5 text-sm">
            <Checkbox
              data-testid="remove-team-bots"
              checked={botsToo}
              onCheckedChange={(on) => setBotsToo(on === true)}
            />
            Remove its bots too
          </label>
        )}
      </ActionDialog>
    );
  return (
    <ActionDialog
      testId="group-dialog"
      size="medium"
      title={group ? 'Group settings' : 'New group'}
      description="One chat with a few bots. They can ask each other there and hand each other work, each at its own cost."
      error={error}
      aside={
        group && (
          <Button type="button" variant="ghost" onClick={() => setRemoving(true)}>
            Remove
          </Button>
        )
      }
      submit={{
        label: group ? 'Save' : 'Create',
        testId: 'save-group',
        disabled: acting || !name.trim() || members.length < FEWEST || members.length > MOST,
      }}
      onCancel={close}
      onSubmit={(form) => {
        const typed = new FormData(form);
        const rules = String(typed.get('rules') ?? '').trim();
        const budget = String(typed.get('budget') || 0);
        void act(async () => {
          const refused = await save(rules, budget);
          await props.onChanged();
          setError(refused);
          if (!refused) close();
          return undefined;
        });
      }}
    >
      <div className="space-y-2">
        <Label htmlFor="group-name">Name</Label>
        <Input
          id="group-name"
          value={name}
          maxLength={40}
          onChange={({ target }) => setName(target.value)}
        />
      </div>
      <fieldset className="space-y-1">
        <legend className="mb-1 font-medium text-sm">
          Bots, {FEWEST} to {MOST}
        </legend>
        {(bots.bots ?? []).map((bot) => {
          const on = members.includes(bot.name);
          return (
            // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control
            <label
              key={bot.id}
              className="flex items-center gap-2.5 py-1 text-sm has-disabled:text-muted-foreground"
            >
              <Checkbox
                data-testid={`member-${bot.name}`}
                checked={on}
                disabled={!on && members.length >= MOST}
                onCheckedChange={(add) =>
                  setMembers(
                    add ? [...members, bot.name] : members.filter((each) => each !== bot.name),
                  )
                }
              />
              <BotAvatar avatar={bot.avatar} size={24} />
              <span className="min-w-0 flex-1 truncate">{botLabel(bot.name)}</span>
              <span className="text-muted-foreground text-xs">{bot.project ?? 'General'}</span>
            </label>
          );
        })}
      </fieldset>
      <div className="space-y-2">
        <Label htmlFor="group-lead">Lead, which gives the final answer</Label>
        <NativeSelect
          id="group-lead"
          value={lead}
          disabled={!members.length}
          onChange={({ target }) => setLead(target.value)}
        >
          {members.map((name) => (
            <NativeSelectOption key={name} value={name}>
              {botLabel(name)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      <div className="space-y-2">
        <Label htmlFor="group-rules">Shared rules (optional)</Label>
        <Textarea
          id="group-rules"
          name="rules"
          rows={4}
          className="max-h-56"
          maxLength={2000}
          defaultValue={group?.rules ?? ''}
          placeholder="What every bot of the group keeps to"
        />
      </div>
      {group && (
        <div className="space-y-2">
          <Label htmlFor="group-budget">Shared budget a week, in dollars (optional)</Label>
          <Input
            id="group-budget"
            name="budget"
            type="number"
            min={0}
            step="any"
            className="w-28"
            defaultValue={group.budgetUsdPerWeek || ''}
          />
        </div>
      )}
    </ActionDialog>
  );
}
