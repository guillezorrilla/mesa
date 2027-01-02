import type { BotItem } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { BotPicker, ME } from '../../../BotPicker';
import { botLabel } from '../../../botName';
import type { Bots } from '../../../useBots';
import type { BotWork } from '../../useBotWork';

/** Gives an open item to another bot, or to the person. */
export function HandOver(props: {
  bots: Bots;
  work: BotWork;
  item: BotItem;
  onClose: () => void;
  onDone: () => Promise<void>;
}) {
  const { item, work } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const [to, setTo] = useState<string>();
  const [failed, setFailed] = useState<string>();
  const own = work.bot.name;
  const mine = item.assignee === 'person';
  const others = (props.bots.bots ?? []).filter(({ name }) => mine || name !== own);
  const at = item.state === 'running' || item.state === 'queued' ? item.worker : undefined;
  const worker = item.workers.find(({ id }) => id === at);
  return (
    <ActionDialog
      testId="hand-over"
      title={`Hand over #${item.number}`}
      description="Its links, comments and history stay with it. A bot is told at once, a paused one when it resumes."
      error={failed}
      submit={{
        label: acting ? 'Handing over...' : 'Hand over',
        testId: 'confirm-hand-over',
        disabled: acting || !to,
      }}
      onCancel={props.onClose}
      onSubmit={(form) =>
        void act(async () => {
          if (!to) return undefined;
          const note = String(new FormData(form).get('note') ?? '').trim();
          const target = to === ME ? undefined : to;
          const handed = await call('bots.itemHand', { id: item.id, to: target, note });
          if (!handed.ok) {
            setFailed(handed.error.message);
            return undefined;
          }
          props.onClose();
          await props.onDone();
          const { warning } = handed.data;
          if (warning) return { text: warning, tone: 'alert' };
          const who = target ? botLabel(target) : 'You';
          return {
            text: `${who} ${target ? 'has' : 'have'} #${item.number} now.`,
            tone: 'confirmation',
          };
        })
      }
    >
      <BotPicker
        label="Who takes it"
        bots={others}
        me={mine ? undefined : `${botLabel(own)} starts no work on it`}
        value={to}
        onChange={setTo}
      />
      {at && (
        <Muted size="xs">
          {worker?.name ?? 'Its worker'} keeps working on it under {botLabel(own)}. What it reports
          goes to the new owner too.
        </Muted>
      )}
      <div className="space-y-2">
        <Label htmlFor="hand-note">Note (optional)</Label>
        <Textarea id="hand-note" name="note" rows={2} maxLength={2000} />
      </div>
    </ActionDialog>
  );
}
