import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Working } from '@/components/status/Working';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/calls/useCommand';
import { BotPicker } from '../BotPicker';
import { botLabel } from '../botName';
import { useChatStart } from '../chats/useChatStart';
import type { Bots } from '../useBots';
import { HandedWorkFacts } from './HandedWorkFacts';
import { useHandedWork } from './useHandedWork';

/** What a bot can be given: a ticket by its id, a pull request by its URL, or a session's work. */
export type Given = {
  task: string;
  /** The Atlassian site of a Jira ticket. */
  site?: string;
  /** What a person calls it, such as LC-12 or #7. */
  called: string;
  /** A session, whose folder the bot takes over: what that is shows before it is sent. */
  work?: boolean;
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
  const handed = useHandedWork(given.work ? given.task : undefined);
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
      title={given.work ? 'Send this session to a bot' : `Send ${given.called} to a bot`}
      description={
        given.work
          ? `${given.called} goes on in the same folder, in a new chat with the bot.`
          : 'It works on it in a new chat, apart from its Home chat.'
      }
      error={chat.refused?.why ?? handed.refused}
      submit={{
        label: chat.label(handed.asks.length > 0 ? 'Stop it and send' : 'Send'),
        testId: 'confirm-send',
        disabled: chat.acting || !name || Boolean(given.work && !handed.work),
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
          async (yes) =>
            handed.checked(
              await call('bots.send', { name, task, site, note, yes, stop: handed.asks }),
            ),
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
          void handed.look(picked);
        }}
      />
      {given.work && name && !handed.refused && (
        <div aria-live="polite">
          {handed.work ? (
            <HandedWorkFacts work={handed.work} />
          ) : (
            <Working>Reading the folder...</Working>
          )}
        </div>
      )}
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
