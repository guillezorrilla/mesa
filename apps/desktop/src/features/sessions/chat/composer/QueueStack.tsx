import type { ChatQueued, GuardrailCheck, SessionChat } from '@mesa/core';
import { Pencil, X } from 'lucide-react';
import { use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';
import { GuardrailDialog, guardrailOf } from '../../dialogs/GuardrailDialog';
import { MessageContext } from '../actions/useMessageActions';

type Delivery = 'convert' | 'deliver';
type Props = { session: string; chat: SessionChat; working: boolean; blocked: boolean };
function Pending({ session, chat, working, blocked, message }: Props & { message: ChatQueued }) {
  const [draft, setEdit] = useKept(`${use(MessageContext)?.key}.edit.${message.id}`);
  const edit = message.editing ? (draft ?? message.text) : undefined;
  const [ask, confirm] = useState<{
    check: GuardrailCheck;
    action: Delivery;
    original: ChatQueued;
  }>();
  const [error, setError] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  const change = (action: 'edit' | 'cancel' | 'begin' | 'back' | Delivery, original?: ChatQueued) =>
    void act(async () => {
      const result = await call('chat.submit', {
        action: action === 'begin' || action === 'back' ? 'edit' : action,
        session,
        yes: Boolean(original),
        message: original ?? {
          ...message,
          editing: action === 'begin',
          text: action === 'edit' ? (edit ?? message.text) : message.text,
        },
      });
      confirm(undefined);
      if (!result.ok) {
        const check = guardrailOf(result.error);
        if (
          check?.verdict === 'ask' &&
          !original &&
          (action === 'convert' || action === 'deliver')
        ) {
          confirm({ check, action, original: message });
          return;
        }
        setError(result.error.message);
        return;
      }
      if (action !== 'begin') setEdit(undefined);
      setError(undefined);
      return;
    });
  return (
    <li className="flex flex-wrap items-center gap-1 border-border/60 border-b py-1 text-xs last:border-0">
      {edit === undefined ? (
        <span className="min-w-0 flex-1 truncate">
          {message.text} {message.files.map((f) => f.name).join(', ')}
        </span>
      ) : (
        <Textarea
          aria-label="Queued prompt"
          rows={1}
          autoFocus
          className="min-w-0 flex-1"
          value={edit}
          disabled={acting}
          onChange={(e) => setEdit(e.target.value)}
        />
      )}
      {edit === undefined ? (
        <>
          {(!working || chat.delivery !== 'next') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={blocked || acting}
              onClick={() => change(working ? 'convert' : 'deliver')}
            >
              {!working ? 'Send now' : chat.delivery === 'steer' ? 'Steer' : 'Send mid-turn'}
            </Button>
          )}
          <IconButton
            label="Edit queued message"
            icon={Pencil}
            disabled={acting}
            onClick={() => change('begin')}
          />
          <IconButton
            label="Cancel queued message"
            icon={X}
            disabled={acting}
            onClick={() => change('cancel')}
          />
        </>
      ) : (
        <>
          <Button size="sm" variant="ghost" disabled={acting} onClick={() => change('back')}>
            Back
          </Button>
          <Button
            size="sm"
            disabled={acting || (!edit.trim() && !message.files.length)}
            onClick={() => change('edit')}
          >
            Save
          </Button>
        </>
      )}
      {ask && (
        <GuardrailDialog
          action="send"
          about={`this queued prompt goes to ${session}`}
          check={ask.check}
          disabled={blocked || acting}
          onConfirm={() => change(ask.action, ask.original)}
          onCancel={() => confirm(undefined)}
        />
      )}
      {(error || message.error) && (
        <ErrorLine className="w-full">{error ?? message.error}</ErrorLine>
      )}
    </li>
  );
}
export function QueueStack(props: Props) {
  if (!props.chat.queue?.length) return null;
  return (
    <section
      aria-label="Queued messages"
      className="max-h-44 overflow-auto rounded-xl border px-3 py-1"
    >
      <p role="status" className="text-muted-foreground text-xs">
        {props.chat.queue.length} queued
      </p>
      <ol>
        {props.chat.queue.map((message) => (
          <Pending {...props} key={message.id} message={message} />
        ))}
      </ol>
    </section>
  );
}
