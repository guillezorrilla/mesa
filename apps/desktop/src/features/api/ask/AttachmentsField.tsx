import type { ApiAttachment } from '@mesa/core/browser';
import { Plus, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { MessageText } from './MessagePreview';

const names = { request: 'Request', response: 'Response', project: 'Project' };

export function ReusedContext({ parts }: { parts: ApiAttachment[] }) {
  return parts.length ? (
    <p className="text-muted-foreground text-xs">
      Already in this conversation: {parts.map(({ kind }) => kind).join(', ')}.
    </p>
  ) : null;
}

/** A sanitized part, word for word as the agent reads it. */
export function AttachmentPreview({
  attachment: { kind, text },
  onRemove,
  disabled,
}: {
  attachment: ApiAttachment;
  onRemove?: () => void;
  disabled?: boolean;
}) {
  return (
    <li className="rounded-lg border bg-panel px-3 py-1.5">
      <FoldGroup
        name={names[kind]}
        folded
        action={
          <div className="flex min-w-0 items-center gap-2 pl-3">
            <span className="truncate font-mono text-muted-foreground text-xs">
              {text.split('\n')[0]}
            </span>
            {onRemove && (
              <IconButton
                label={`Remove ${names[kind].toLowerCase()}`}
                icon={X}
                size="icon-xs"
                disabled={disabled}
                onClick={onRemove}
              />
            )}
          </div>
        }
      >
        <MessageText>{text}</MessageText>
      </FoldGroup>
    </li>
  );
}

/** What goes with the question, each part removable, and what was removed offered back. */
export function AttachmentsField(props: {
  attachments: ApiAttachment[];
  reused: ApiAttachment[];
  /** The parts this exchange has that were removed. */
  removed: ('request' | 'response')[];
  /** The agent read a removed part earlier in this conversation. */
  remembered: boolean;
  onToggle: (part: 'request' | 'response') => void;
  /** Absent where the session already runs in its project. */
  onRemoveProject?: () => void;
  disabled: boolean;
}) {
  const { attachments, removed, disabled } = props;
  const remove = ({ kind }: ApiAttachment) =>
    kind === 'project' ? props.onRemoveProject : () => props.onToggle(kind);
  return (
    <section aria-label="Attached context" className="grid gap-2">
      <h3 className="font-medium text-sm">Attached context</h3>
      {attachments.length > 0 ? (
        <ul className="grid gap-1.5">
          {attachments.map((each) => (
            <AttachmentPreview
              key={each.kind}
              attachment={each}
              onRemove={remove(each)}
              disabled={disabled}
            />
          ))}
        </ul>
      ) : props.reused.length ? null : (
        <p className="text-muted-foreground text-xs">Only your question will be sent.</p>
      )}
      <ReusedContext parts={props.reused} />
      {props.remembered && (
        <p className="text-muted-foreground text-xs">
          The agent already read what you removed. Start a new conversation to leave it out.
        </p>
      )}
      {removed.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {removed.map((part) => (
            <Button
              key={part}
              type="button"
              size="sm"
              variant="ghost"
              disabled={disabled}
              onClick={() => props.onToggle(part)}
            >
              <Plus />
              Add {part}
            </Button>
          ))}
        </div>
      )}
    </section>
  );
}
