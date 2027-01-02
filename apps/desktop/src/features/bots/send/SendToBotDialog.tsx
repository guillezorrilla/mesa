import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/calls/useCommand';
import { BotPicker } from '../BotPicker';
import { botLabel } from '../botName';
import { useChatStart } from '../chats/useChatStart';
import type { Bots } from '../useBots';

/** What a bot can be given: a ticket by its id, or a pull request by its URL. */
export type Given = {
  task: string;
  /** The Atlassian site of a Jira ticket. */
  site?: string;
  /** What a person calls it, such as LC-12 or #7. */
  called: string;
};

/** Gives `given` to a bot, in a new chat of its own that a toast opens. */
export function SendToBotDialog(props: {
  bots: Bots;
  given: Given;
  onSent?: () => void;
  onClose: () => void;
}) {
  const { bots, given, onClose } = props;
  const call = useCall();
  const all = bots.bots ?? [];
  const [name, setName] = useState<string>();
  const open = (session: string) => bots.openView({ kind: 'session', id: session });
  const chat = useChatStart({
    show: (session) => {
      onClose();
      open(session);
    },
  });
  return (
    <ActionDialog
      testId="send-to-bot"
      title={`Send ${given.called} to a bot`}
      description="It works on it in a new chat, apart from its Home chat."
      error={chat.refused?.why}
      submit={{
        label: chat.label('Send'),
        testId: 'confirm-send',
        disabled: chat.acting || !name,
      }}
      onCancel={() => {
        chat.cancel();
        onClose();
      }}
      onSubmit={(form) => {
        if (!name) return;
        const note = String(new FormData(form).get('note') ?? '').trim();
        const { task, site } = given;
        chat.start(
          (yes) => call('bots.send', { name, task, site, note, yes }),
          (sent, cancelled) => {
            if (!cancelled) onClose();
            props.onSent?.();
            const said = `${botLabel(name)} has ${given.called} now.`;
            return {
              text: [said, sent.warning].filter(Boolean).join(' '),
              tone: sent.warning ? 'alert' : 'confirmation',
              link: { label: 'Open chat', onFollow: () => open(sent.session) },
            };
          },
        );
      }}
    >
      <BotPicker
        label="Bot"
        bots={all}
        awake
        value={name}
        onChange={(picked) => {
          setName(picked);
          chat.changed();
        }}
      />
      <div className="space-y-2">
        <Label htmlFor="send-note">Note (optional)</Label>
        <Textarea
          id="send-note"
          name="note"
          rows={2}
          maxLength={4000}
          placeholder="What it should do, or know first"
          onChange={chat.changed}
        />
      </div>
    </ActionDialog>
  );
}
