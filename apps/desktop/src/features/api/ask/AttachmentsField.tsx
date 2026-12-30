import type { ApiAttachment } from '@mesa/core/browser';
import { Plus, X } from 'lucide-react';
import { useState } from 'react';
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
export function AttachmentPreview({ attachment: { kind, text } }: { attachment: ApiAttachment }) {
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
  requestName?: string;
  project: string;
  attachments: ApiAttachment[];
  reused: ApiAttachment[];
  /** The parts this exchange has that were removed. */
  removed: ('request' | 'response')[];
  /** The agent read a removed part earlier: how to ask without it. */
  remembered: string | false;
  onToggle: (part: 'request' | 'response') => void;
  onStartWithout: (kind: ApiAttachment['kind']) => void;
  held: boolean;
  /** Absent where the session already runs in its project. */
  onRemoveProject?: () => void;
  disabled: boolean;
}) {
  const { removed, disabled } = props;
  const attachments = [...props.attachments, ...props.reused];
  const [expanded, setExpanded] = useState<ApiAttachment['kind']>();
  const preview = attachments.find((part) => part.kind === expanded);
  const remove = ({ kind }: ApiAttachment) =>
    kind === 'project' ? props.onRemoveProject : () => props.onToggle(kind);
  return (
    <section aria-label="Attached context" className="grid gap-2">
      {attachments.length > 0 ? (
        <>
          <ul className="flex min-w-0 flex-wrap gap-1">
            {attachments.map((each) => {
              const { kind, text } = each;
              const firstLine = text.split('\n', 1)[0] ?? '';
              const label =
                kind === 'request'
                  ? props.requestName || firstLine
                  : kind === 'project'
                    ? props.project
                    : firstLine;
              const failed = kind === 'response' && label.startsWith('No response. ');
              const fresh =
                props.reused.includes(each) || (kind === 'project' && !props.onRemoveProject);
              const onRemove = fresh ? () => props.onStartWithout(kind) : remove(each);
              const destination = props.held && kind !== 'project' ? ' in Main checkout' : '';
              return (
                <li
                  key={kind}
                  className="flex min-w-0 max-w-full items-center rounded-md border bg-panel text-xs"
                >
                  <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    className="min-w-0 shrink gap-1 px-1.5 font-normal"
                    aria-label={`Inspect ${kind}`}
                    aria-expanded={expanded === kind}
                    onClick={() => setExpanded(expanded === kind ? undefined : kind)}
                  >
                    <span className="text-muted-foreground">{failed ? 'Error' : names[kind]}</span>
                    <span className="truncate">
                      {failed ? label.slice('No response. '.length) : label}
                    </span>
                  </Button>
                  {onRemove && (
                    <IconButton
                      label={
                        fresh ? `New conversation${destination} without ${kind}` : `Remove ${kind}`
                      }
                      icon={X}
                      size="icon-xs"
                      disabled={disabled}
                      onClick={onRemove}
                    />
                  )}
                </li>
              );
            })}
          </ul>
          {preview && <MessageText>{preview.text}</MessageText>}
        </>
      ) : (
        <p className="text-muted-foreground text-xs">Only your question will be sent.</p>
      )}
      <ReusedContext parts={props.reused} />
      {props.remembered && (
        <p className="text-muted-foreground text-xs">
          The agent already read what you removed. {props.remembered}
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
