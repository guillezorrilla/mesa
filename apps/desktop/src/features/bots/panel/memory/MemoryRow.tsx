import { lineDay } from '@mesa/core/browser';
import { Pencil, Trash2 } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { FACT_CHARS } from './MemoryLines';
import type { Memory, ShownLine } from './useBotMemory';

/** One line and its day; Edit and Remove take the day's place with the pointer or the focus. */
export function MemoryRow(props: {
  line: ShownLine;
  memory: Memory;
  /** What the person is making of it, while they are. */
  draft?: string;
  onDraft: (text: string | undefined) => void;
}) {
  const { line, memory, draft, onDraft } = props;
  if (draft !== undefined) {
    const close = () => onDraft(undefined);
    const save = async () => {
      if (!draft.trim() || memory.acting) return;
      if (draft.trim() === line.text || (await memory.edit(line, draft.trim()))) close();
    };
    return (
      <li className="space-y-2 py-1.5">
        <Textarea
          autoFocus
          rows={2}
          aria-label="Line"
          maxLength={FACT_CHARS}
          value={draft}
          onChange={({ target }) => onDraft(target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              event.stopPropagation();
              close();
            } else if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
              // A line of the memory is one line.
              event.preventDefault();
              void save();
            }
          }}
        />
        <div className="flex justify-end gap-2">
          <Button size="xs" variant="ghost" onClick={close}>
            Cancel
          </Button>
          <Button size="xs" disabled={memory.acting || !draft.trim()} onClick={() => void save()}>
            Save
          </Button>
        </div>
      </li>
    );
  }
  return (
    <li className="group/line flex items-start gap-3 py-1.5 text-sm">
      <div className="min-w-0 flex-1">
        <p className="break-words leading-relaxed">{line.text}</p>
        {line.more && <Muted className="whitespace-pre-wrap break-words">{line.more.trim()}</Muted>}
      </div>
      <div className="relative min-w-16 shrink-0 text-right">
        {line.date && (
          <time
            dateTime={line.date}
            className="text-muted-foreground text-xs leading-relaxed tabular-nums group-focus-within/line:opacity-0 group-hover/line:opacity-0"
          >
            {lineDay(line.date)}
          </time>
        )}
        <div className="absolute -top-1 right-0 flex opacity-0 group-focus-within/line:opacity-100 group-hover/line:opacity-100">
          <IconButton
            label={`Edit: ${line.text}`}
            icon={Pencil}
            disabled={memory.acting}
            onClick={() => onDraft(line.text)}
          />
          <IconButton
            label={`Remove: ${line.text}`}
            icon={Trash2}
            disabled={memory.acting}
            onClick={() => void memory.remove(line)}
          />
        </div>
      </div>
    </li>
  );
}
