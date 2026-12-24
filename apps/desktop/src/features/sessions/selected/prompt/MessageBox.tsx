import type { ManagedRow, SavedPrompt } from '@mesa/core';
import { takesImage, takesPrompt } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { cn } from '@/lib/utils';
import { PromptComposer } from './PromptComposer';
import { QueuedMessagesPanel } from './QueuedMessagesPanel';
import type { PromptInsert } from './usePromptInsert';
import type { SessionPrompt } from './useSessionPrompt';

/**
 * The selected session's message box, opened from its Session actions: a prompt with a saved one
 * or an image, and the replies its phone queued, which outlive the session. Closed, it keeps
 * what was typed.
 */
export function MessageBox(props: {
  row: ManagedRow;
  acting: boolean;
  prompt: SessionPrompt;
  insert: PromptInsert;
  savedPrompts?: readonly SavedPrompt[];
  onClose: () => void;
}) {
  const { row, prompt, insert } = props;
  const title = takesPrompt(row) ? 'Send a message' : 'Messages';
  return (
    <section
      aria-label={title}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.defaultPrevented) return;
        // A saved prompts menu's Escape bubbles here through React's tree.
        if (!event.currentTarget.contains(event.target as Node)) return;
        event.preventDefault();
        props.onClose();
      }}
      className={cn(
        'absolute top-full right-0 z-30 mt-2 grid w-[26rem] gap-3 rounded-lg border bg-popover p-3 shadow-lg',
        !insert.boxOpen && 'hidden',
      )}
    >
      <header className="flex items-center justify-between">
        <h3 className="font-medium text-sm">{title}</h3>
        <IconButton label="Close the message box" icon={X} onClick={props.onClose} />
      </header>
      {takesPrompt(row) && (
        <PromptComposer
          sessionId={row.id}
          acting={props.acting}
          image={prompt.image}
          promptField={insert.promptField}
          savedPrompts={props.savedPrompts}
          onInsert={insert.insertPrompt}
          onSend={(text, form, image) => prompt.send(row.id, text, form, false, image)}
          onPickImage={takesImage(row) ? () => prompt.pickImage(row.id) : undefined}
          onClearImage={prompt.clearImage}
        />
      )}
      <QueuedMessagesPanel sessionId={row.id} />
    </section>
  );
}
