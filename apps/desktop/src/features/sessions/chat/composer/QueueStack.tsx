import type { ChatQueued, SessionChat } from '@mesa/core';
import { Pencil, X } from 'lucide-react';
import { use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { GuardrailDialog } from '../../dialogs/GuardrailDialog';
import { ChatReading } from '../reading/reading';
import { midTurn, submitsPrompt } from './delivery';
import { useQueuedMessage } from './useQueuedMessage';

type Props = { session: string; chat: SessionChat; working: boolean; blocked: boolean };
function Pending({ session, chat, working, blocked, message }: Props & { message: ChatQueued }) {
  const { edit, setEdit, acting, change, error, ask, confirm } = useQueuedMessage(session, message);
  const { settings } = use(ChatReading);
  const canSave = !acting && Boolean(edit?.trim() || message.files.length);
  const save = () => {
    if (canSave) change('edit');
  };
  const sendNow = working ? midTurn[chat.delivery ?? 'midTurn'] : undefined;
  return (
    <li className="flex flex-wrap items-center justify-end gap-1 border-border/60 border-b py-1 text-[13px] last:border-0">
      {edit === undefined ? (
        <span className="min-w-0 flex-1 truncate">
          {message.text} {message.files.map((f) => f.name).join(', ')}
        </span>
      ) : (
        <Textarea
          aria-label="Queued prompt"
          rows={1}
          autoFocus
          className="max-h-[15vh] min-h-11 basis-full resize-none bg-background focus-visible:ring-1"
          onKeyDown={(event) => {
            if (event.defaultPrevented || event.nativeEvent.isComposing) return;
            if (event.key !== 'Escape' && !submitsPrompt(event, settings.shortcut)) return;
            event.stopPropagation();
            event.preventDefault();
            if (event.key === 'Escape') change('back');
            else save();
          }}
          value={edit}
          disabled={acting}
          onChange={(e) => setEdit(e.target.value)}
        />
      )}
      {edit === undefined ? (
        <>
          {sendNow?.action !== 'queue' && (
            <Button
              size="sm"
              variant="ghost"
              disabled={blocked || acting}
              onClick={() => change(working ? 'convert' : 'deliver')}
            >
              {sendNow?.label ?? 'Send now'}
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
            Cancel
          </Button>
          <Button size="sm" disabled={!canSave} onClick={save}>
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
      className="max-h-[30vh] overflow-auto rounded-xl border bg-panel px-3 pt-2 pb-1"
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
