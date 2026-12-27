import type { ChatStepLine } from '@mesa/core';
import { Brain, ChevronRight } from 'lucide-react';
import { use, useLayoutEffect, useRef } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { ChatReading, useRowChoice } from '../reading/reading';

export function ThinkingBlock({ step }: { step: ChatStepLine }) {
  const [open, setOpen] = useRowChoice(`thought:${step.id}`, use(ChatReading).settings.thinking);
  const body = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const live = step.status === 'running';
  const text = step.thinking ?? step.line;
  useLayoutEffect(() => {
    const el = body.current;
    if (!open || !el) return;
    // React replacing the text node would clear a selection before we could check it.
    const doc = el.ownerDocument;
    const update = () => {
      const selection = doc.getSelection();
      if (
        selection &&
        !selection.isCollapsed &&
        (el.contains(selection.anchorNode) ||
          el.contains(selection.focusNode) ||
          selection.containsNode(el, true))
      )
        return;
      doc.removeEventListener('selectionchange', update);
      el.textContent = text;
      if (live && follow.current) el.scrollTop = el.scrollHeight;
    };
    doc.addEventListener('selectionchange', update);
    update();
    return () => doc.removeEventListener('selectionchange', update);
  }, [text, live, open]);
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="max-w-full justify-start rounded-full text-[13px]"
      >
        <Brain aria-hidden />
        Thinking
        <ChevronRight
          aria-hidden
          className={cn(
            'motion-safe:transition-transform motion-safe:duration-200',
            open && 'rotate-90',
          )}
        />
        {!open && live && (
          <span aria-hidden className="min-w-0 truncate font-normal [direction:rtl]">
            <bdi>{text.slice(-240)}</bdi>
          </span>
        )}
      </Button>
      {open && (
        <div
          ref={body}
          className="ml-4 motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-top-1 motion-safe:duration-200 max-h-60 overflow-y-auto whitespace-pre-wrap border-l pl-3 leading-relaxed [overflow-wrap:anywhere]"
          onWheel={(event) => {
            if (event.deltaY < 0) follow.current = false;
          }}
          onScroll={(event) => {
            const el = event.currentTarget;
            follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 2;
          }}
        />
      )}
    </>
  );
}
