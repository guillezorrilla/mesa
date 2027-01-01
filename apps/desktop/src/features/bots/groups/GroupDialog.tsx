import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { FEWEST, MOST } from './limits';

/** Makes a group of bots there are; its settings are beside its chat (GroupSettings). */
export function GroupDialog({ bots }: { bots: Bots }) {
  const call = useCall();
  const { act, acting } = useAct();
  const [members, setMembers] = useState<readonly string[]>([]);
  const [picked, setLead] = useState('');
  const [typed, setName] = useState<string>();
  const [error, setError] = useState<string>();
  const lead = members.includes(picked) ? picked : (members[0] ?? '');
  // Until the person types one, its bots name it.
  const name = typed ?? members.map(botLabel).join(', ').slice(0, 40);
  return (
    <ActionDialog
      testId="group-dialog"
      size="medium"
      title="New group"
      description="One chat with a few bots. They can ask each other there and hand each other work, each at its own cost."
      error={error}
      submit={{
        label: 'Create',
        testId: 'save-group',
        disabled: acting || !name.trim() || members.length < FEWEST || members.length > MOST,
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={(form) => {
        const rules = String(new FormData(form).get('rules') ?? '').trim();
        void act(async () => {
          const made = await call('bots.groupCreate', { name, members, lead, rules });
          if (!made.ok) {
            setError(made.error.message);
            return undefined;
          }
          await bots.refresh();
          bots.closeDialog();
          bots.openView({ kind: 'bot-group', id: made.data.id });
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
          placeholder="What every bot of the group keeps to"
        />
      </div>
    </ActionDialog>
  );
}
