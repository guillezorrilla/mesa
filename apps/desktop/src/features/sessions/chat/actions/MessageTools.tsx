import { Pin, PinOff } from 'lucide-react';
import { use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Textarea } from '@/components/ui/textarea';
import { MessageContext } from './useMessageActions';

export function MessageTools() {
  const actions = use(MessageContext);
  if (!actions) return null;
  const { pins, pin, jump, edit, setEdit, forks, fork, acting } = actions;
  const point = edit && forks?.before.get(edit.id);
  return (
    <>
      {pins.length > 0 && (
        <Popover>
          <PopoverTrigger asChild>
            <Button type="button" variant="ghost" size="sm" className="justify-self-start">
              <Pin aria-hidden />
              Pinned ({pins.length})
            </Button>
          </PopoverTrigger>
          <PopoverContent
            align="start"
            aria-label="Pinned messages"
            className="max-h-72 overflow-auto p-1"
          >
            {pins.map((p) => (
              <div key={p.id} className="flex items-center">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="min-w-0 flex-1 justify-start"
                  onClick={() => jump(p.id)}
                >
                  <span className="truncate">{p.text}</span>
                </Button>
                <IconButton icon={PinOff} label="Unpin" onClick={() => pin(p)} />
              </div>
            ))}
          </PopoverContent>
        </Popover>
      )}
      {edit && point && (
        <ActionDialog
          title="Edit and resend"
          description="Send the edited prompt in a new session starting before this turn. The original stays here."
          testId="edit-chat"
          size="medium"
          submit={{ label: 'Send in fork', testId: 'send-in-fork', disabled: acting }}
          onCancel={() => setEdit(undefined)}
          onSubmit={(form) => {
            const text = String(new FormData(form).get('prompt') ?? '');
            if (text.trim()) fork(point, { text, form });
          }}
        >
          <Textarea
            required
            name="prompt"
            aria-label="Edited prompt"
            defaultValue={edit.text}
            rows={5}
          />
        </ActionDialog>
      )}
    </>
  );
}
