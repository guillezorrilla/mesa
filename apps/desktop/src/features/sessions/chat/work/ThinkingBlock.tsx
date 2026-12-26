import type { ChatStepLine } from '@mesa/core';
import { Brain, ChevronRight } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { Button } from '@/components/ui/button';

export function ThinkingBlock({ step }: { step: ChatStepLine }) {
  const [open, setOpen] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const live = step.status === 'running';
  const text = step.thinking ?? step.line;
  useLayoutEffect(() => {
    const el = body.current;
    if (!open || !live || !el || !follow.current || !text) return;
    const selection = el.ownerDocument.getSelection();
    if (selection && !selection.isCollapsed && selection.containsNode(el, true)) return;
    el.scrollTop = el.scrollHeight;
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
        <ChevronRight aria-hidden className={open ? 'rotate-90' : ''} />
        {!open && live && (
          <span aria-hidden className="min-w-0 truncate font-normal [direction:rtl]">
            <bdi>{text.slice(-240)}</bdi>
          </span>
        )}
      </Button>
      {open && (
        <div
          ref={body}
          className="ml-4 max-h-60 overflow-y-auto whitespace-pre-wrap border-l pl-3 leading-relaxed [overflow-wrap:anywhere]"
          onWheel={(event) => {
            if (event.deltaY < 0) follow.current = false;
          }}
          onScroll={(event) => {
            const el = event.currentTarget;
            follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 2;
          }}
        >
          {text}
        </div>
      )}
    </>
  );
}
