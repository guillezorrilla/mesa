import { MarkdownView } from '@/components/text/MarkdownView';
import { externalLink } from '@/components/text/markdown/externalLink';
import { READING } from '@/components/text/prose';
import { cn } from '@/lib/utils';

/**
 * What someone or an agent wrote, as Markdown. A new line is one, as on the provider. `row`: three
 * lines of it at most, a step smaller, with no links, as the row itself is pressed.
 */
export function SaidText({ text, row }: { text: string; row?: boolean }) {
  return (
    <div
      className={cn(
        READING,
        'text-foreground [&>:first-child]:mt-0 [&_br]:hidden [&_:is(p,li:not(:has(>:is(p,ul,ol,pre,input))))]:whitespace-pre-line',
        // The height too, as a code block has lines that the clamp does not count.
        row &&
          'line-clamp-3 max-h-[3lh] space-y-0 text-[13px] leading-5 [&_:not(pre)>code]:py-0 [&_:not(pre)>code]:text-xs [&_:is(h1,h2,h3)]:mt-0 [&_:is(h1,h2,h3)]:text-[13px] [&_pre]:p-1',
      )}
    >
      <MarkdownView words text={text} link={row ? undefined : externalLink} />
    </div>
  );
}
