import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';
import { Textarea } from '../ui/textarea';
import { LineNumbers } from './LineNumbers';
import { ColouredCode } from './markdown/ColouredCode';

/** shortcut: longer text stays plain while it is typed, as each key colours all of it; colour the lines on screen when one is missed. */
const LIVE_CHARS = 20_000;
const LIVE_LINES = 100;

/**
 * Code typed in a native text field, with line numbers and the editor's colours. The field keeps the
 * text, caret, selection and undo; its letters are see-through, and the same text is drawn over it.
 */
export function CodeField({
  value,
  language,
  className,
  ...props
}: { value: string; language?: string } & Omit<ComponentProps<'textarea'>, 'value'>) {
  const live = value.length <= LIVE_CHARS && value.split('\n', LIVE_LINES + 1).length <= LIVE_LINES;
  return (
    <div
      data-slot="code-field"
      className={cn(
        'overflow-auto rounded-md border border-input bg-background font-mono text-[13px] leading-[22px] has-[textarea:focus-visible]:border-ring has-[textarea:focus-visible]:ring-[3px] has-[textarea:focus-visible]:ring-ring/80 has-[textarea[aria-invalid=true]]:border-destructive',
        className,
      )}
    >
      <div className="flex min-h-full w-max min-w-full py-1.5">
        <LineNumbers text={value} className="sticky left-0 z-10 bg-background" />
        <div className="relative flex-1">
          <Textarea
            {...props}
            value={value}
            spellCheck={false}
            className="absolute inset-0 field-sizing-fixed size-full min-h-0 resize-none overflow-hidden rounded-none border-0 p-0 text-[13px] text-transparent leading-[22px] whitespace-pre caret-foreground shadow-none focus-visible:ring-0 md:text-[13px] dark:bg-transparent"
          />
          <ColouredCode
            aria-hidden
            className="pointer-events-none relative pr-3 whitespace-pre"
            code={value}
            language={live ? language : undefined}
          />
        </div>
      </div>
    </div>
  );
}
