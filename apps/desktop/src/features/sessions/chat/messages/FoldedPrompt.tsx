import { ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useRowChoice } from '../reading/reading';
import { YOU } from './ChatRow';

/** A long prompt Mesa wrote, in one line that opens it. */
export function FoldedPrompt({ summary, text, id }: { id: string; summary: string; text: string }) {
  const [open, setOpen] = useRowChoice(`prompt:${id}`, false);
  return (
    <div className="flex min-w-0 max-w-full flex-col items-end gap-2">
      <button
        type="button"
        aria-expanded={open}
        className="flex max-w-full items-center gap-1 rounded-md px-1.5 py-0.5 text-[13px] text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => setOpen(!open)}
      >
        <span className="truncate">{summary}</span>
        <ChevronRight
          aria-hidden
          className={cn('size-3.5 shrink-0 transition-transform', open && 'rotate-90')}
        />
      </button>
      {open && <div className={YOU}>{text}</div>}
    </div>
  );
}
