import type { Config, SharedMessage } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { CommandOutput } from '../chat/commands/CommandCardFrame';
import { ChatRow } from '../chat/messages/ChatRow';
import { EditedFiles } from '../chat/messages/EditedFiles';

/** How many of the newest messages show before the person asks for the rest. */
const SHOWN = 40;

/**
 * The messages of someone else's session as a chat's rows. Their words are untrusted: Markdown
 * without HTML, images or live links.
 */
export function SharedMessages(props: {
  messages: SharedMessage[];
  terminal?: Config['terminal'];
  onCopyCode: (code: string) => void;
}) {
  const { messages } = props;
  const [all, setAll] = useState(false);
  const from = all ? 0 : Math.max(0, messages.length - SHOWN);
  return (
    <ol className="flex flex-col gap-6">
      {from > 0 && (
        <li className="self-center">
          <Button variant="ghost" size="sm" onClick={() => setAll(true)}>
            Show {from} earlier
          </Button>
        </li>
      )}
      {messages.slice(from).map((message, index) => {
        const id = `shared-${from + index}`;
        const { at, text } = message;
        if (message.from === 'command')
          return (
            <li key={id} className="flex w-full flex-col gap-2 rounded-lg border bg-card p-3">
              <code className="break-words font-mono text-sm">{text}</code>
              <CommandOutput output={message.output} terminal={props.terminal} />
            </li>
          );
        if (message.from !== 'steps')
          return (
            <ChatRow
              key={id}
              message={{ id, at, text, from: message.from }}
              onCopyCode={props.onCopyCode}
            />
          );
        const steps = (message.steps ?? []).map((step, n) => ({ ...step, id: `${id}-${n}` }));
        return [
          <ChatRow
            key={id}
            message={{ id, at, text, from: 'steps', steps }}
            onCopyCode={props.onCopyCode}
          />,
          message.edits?.length ? (
            <li key={`${id}-files`}>
              <EditedFiles turn={id} files={message.edits} />
            </li>
          ) : null,
        ];
      })}
    </ol>
  );
}
