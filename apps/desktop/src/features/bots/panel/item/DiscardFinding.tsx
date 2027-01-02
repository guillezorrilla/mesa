import type { BotItem, FindingOutcome } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';

type Why = Exclude<FindingOutcome, 'recovered'>;
const WHY: readonly (readonly [Why, string, string])[] = [
  ['not-valid', 'Not valid', 'It is not a real problem.'],
  ['wont-fix', "Won't fix", 'It is real, and stays as it is.'],
  ['duplicate', 'Duplicate', 'Another finding covers it.'],
  ['fixed', 'Already fixed', 'It is solved. If it returns, the bot opens it again.'],
];

/** Closes a finding that needs no fix, with the reason its bot reads on later checks. */
export function DiscardFinding(props: {
  item: BotItem;
  /** The bot's other open findings, one of which a duplicate repeats. */
  others: readonly BotItem[];
  onClose: () => void;
  onDone: () => Promise<void>;
}) {
  const call = useCall();
  const { act, acting } = useAct();
  const [why, setWhy] = useState<Why>();
  const [failed, setFailed] = useState<string>();
  const asks = props.item.needs.some(({ kind }) => kind === 'gate');
  return (
    <ActionDialog
      testId="discard-finding"
      title={`Discard finding #${props.item.number}`}
      description={`The bot reads your reason on later checks, and opens the finding again only with new evidence.${asks ? ' What it asks you now stays unanswered.' : ''}`}
      error={failed}
      submit={{
        label: acting ? 'Discarding...' : 'Discard',
        testId: 'confirm-discard-finding',
        disabled: acting || !why,
      }}
      onCancel={props.onClose}
      onSubmit={(form) =>
        void act(async () => {
          if (!why) return undefined;
          const fields = new FormData(form);
          const said = (name: string) => String(fields.get(name) ?? '').trim();
          const closed = await call('bots.itemClose', {
            id: props.item.id,
            as: why,
            reason: said('reason'),
            of: said('of'),
            unanswered: asks,
          });
          if (!closed.ok) {
            setFailed(closed.error.message);
            return undefined;
          }
          props.onClose();
          await props.onDone();
          return undefined;
        })
      }
    >
      <ChoiceCards label="Why" value={why} choices={WHY} onChange={setWhy} />
      {why === 'duplicate' && props.others.length > 0 && (
        <div className="space-y-2">
          <Label htmlFor="discard-of">The finding that covers it</Label>
          <NativeSelect id="discard-of" name="of" defaultValue="">
            <NativeSelectOption value="">Not said</NativeSelectOption>
            {props.others.map(({ id, number, title }) => (
              <NativeSelectOption key={id} value={id}>
                #{number} {title}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </div>
      )}
      <div className="space-y-2">
        <Label htmlFor="discard-reason">Note for the bot (optional)</Label>
        <Textarea id="discard-reason" name="reason" rows={2} maxLength={500} />
      </div>
    </ActionDialog>
  );
}
