import { Paperclip, Send } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { FileChips } from '@/features/sessions/chat/composer/FileChips';
import type { BotWork } from '../../useBotWork';
import { useItemComment } from './useItemComment';

/** What the person says on an item: kept with it, and told to its bot. Refused, it stays typed here. */
export function CommentBox({ work, id }: { work: BotWork; id: string }) {
  const { label, text, files, update, attachments, send, acting, ready } = useItemComment(work, id);
  return (
    <form
      ref={attachments.form}
      className="shrink-0 space-y-2 border-t p-3"
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        if (!event.dataTransfer.files.length) return;
        event.preventDefault();
        void attachments.add(Array.from(event.dataTransfer.files));
      }}
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      {files.length > 0 && (
        <div className="flex flex-wrap gap-1">
          <FileChips
            files={files}
            onRemove={(file) => update({ files: files.filter((each) => each.path !== file.path) })}
          />
        </div>
      )}
      {attachments.pending && (
        <Muted role="status" size="xs">
          Attaching files...
        </Muted>
      )}
      <div className="flex items-end gap-2">
        <IconButton
          type="button"
          label="Attach a file"
          icon={Paperclip}
          disabled={acting}
          onClick={() => void attachments.pick()}
        />
        <Textarea
          aria-label="Comment"
          placeholder={`Comment to ${label}`}
          rows={1}
          className="max-h-40 min-h-9 resize-none py-1.5"
          value={text}
          maxLength={4000}
          onChange={({ target }) => update({ text: target.value })}
          onPaste={(event) => {
            if (!event.clipboardData.files.length) return;
            event.preventDefault();
            void attachments.add(Array.from(event.clipboardData.files));
          }}
          onKeyDown={(event) => {
            // An input method's Enter takes its word, and sends nothing.
            if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
            event.preventDefault();
            send();
          }}
        />
        <Button type="submit" size="sm" disabled={acting || !ready}>
          <Send aria-hidden /> Send
        </Button>
      </div>
    </form>
  );
}
