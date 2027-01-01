import type { BotGroup } from '@mesa/core';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useChange } from '@/lib/calls/useChange';
import { useSavedText } from '@/lib/useSavedText';
import { SavedInput } from '../../panel/settings/SavedInput';
import type { Bots } from '../../useBots';
import { MemberSettings } from './MemberSettings';

/** What a shared budget starts at once the person wants one, in dollars a week. */
const FIRST_BUDGET = 50;

/** The group's settings, each saved as it is changed. */
export function GroupSettings(props: {
  group: BotGroup;
  bots: Bots;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots } = props;
  const { change, acting } = useChange(props.onChanged);
  /** Counts the refused changes, which each puts the saved text back in its field. */
  const [refused, setRefused] = useState(0);
  const set = async (
    key: 'name' | 'rules' | 'budget' | 'replies' | 'members' | 'lead',
    value: string,
  ) => {
    if (!(await change('bots.groupSet', { id: group.id, key, value }))) setRefused((n) => n + 1);
  };
  const budget = group.budgetUsdPerWeek;
  return (
    <div className="space-y-6 text-sm">
      <div className="space-y-2">
        <Label htmlFor="group-name">Name</Label>
        <SavedInput
          key={refused}
          id="group-name"
          maxLength={40}
          saved={group.name}
          needed="A group needs a name."
          onSave={(name) => void set('name', name)}
          onRevert={() => {}}
        />
      </div>
      <MemberSettings
        group={group}
        bots={bots}
        acting={acting}
        onSet={set}
        onChanged={props.onChanged}
      />
      <div className="space-y-2">
        <h4 className="font-medium">Who answers when you name nobody</h4>
        <SegmentedControl
          label="Who answers when you name nobody"
          wide
          options={[
            ['lead', 'The lead'],
            ['everyone', 'Everyone'],
          ]}
          value={group.replies}
          onChange={(value) => void set('replies', value)}
        />
      </div>
      <Rules
        key={`rules ${refused}`}
        rules={group.rules ?? ''}
        onSave={(rules) => void set('rules', rules)}
      />
      <div className="space-y-2">
        <h4 className="font-medium">Weekly budget</h4>
        <div className="flex flex-wrap items-center gap-3">
          <SegmentedControl
            label="Weekly budget"
            options={[
              ['none', 'No limit'],
              ['shared', 'Shared by all'],
            ]}
            value={budget ? 'shared' : 'none'}
            onChange={(limit) => void set('budget', limit === 'none' ? '0' : String(FIRST_BUDGET))}
          />
          {budget ? (
            <span className="flex items-center gap-1.5 text-muted-foreground">
              $
              <SavedInput
                key={refused}
                aria-label="Dollars a week"
                type="number"
                min={0}
                step="any"
                className="w-24"
                saved={String(budget)}
                needed="Type an amount, or choose No limit."
                onSave={(dollars) => void set('budget', dollars)}
                onRevert={() => {}}
              />
              a week
            </span>
          ) : null}
        </div>
        <Muted size="xs">
          {budget
            ? 'Once it is spent, they start nothing by themselves until the week has passed.'
            : 'Nothing here holds back what they spend. A bot can still have a budget of its own.'}
        </Muted>
      </div>
      <Button
        variant="outline"
        size="sm"
        onClick={() => bots.openDialog({ kind: 'group-remove', id: group.id })}
      >
        <Trash2 aria-hidden /> Remove {group.team ? 'the team' : 'the group'}
      </Button>
    </div>
  );
}

function Rules({ rules, onSave }: { rules: string; onSave: (rules: string) => void }) {
  const { field } = useSavedText({
    value: rules,
    multiline: true,
    onSave: (text) => onSave(String(text)),
  });
  return (
    <div className="space-y-2">
      <Label htmlFor="group-rules">Shared rules</Label>
      <Textarea
        id="group-rules"
        rows={5}
        className="max-h-72"
        maxLength={2000}
        placeholder="What every bot of the group keeps to"
        {...field}
      />
      <Muted size="xs">Each of them reads these at every turn.</Muted>
    </div>
  );
}
