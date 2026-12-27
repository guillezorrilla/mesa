import type { SourcePassage } from '@mesa/core';
import { ArrowUpRight, BookOpen, ChevronRight, FileQuestion, Unplug } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { MarkedText } from '@/components/text/MarkedText';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { Span } from '@/features/git/diff/lines/changedWords';

export function SourceExcerpt({
  source,
  onSelect,
  marks,
}: {
  source: SourcePassage | null;
  onSelect: (path: string) => void;
  marks?: Span[];
}) {
  if (!source || source.unavailable)
    return (
      <div className="flex items-start gap-2 text-sm text-muted-foreground">
        <Unplug aria-hidden className="mt-0.5 size-4 shrink-0" />
        {source ? (
          <span className="break-all">
            {source.snapshot} #{source.paragraph} is unavailable.
          </span>
        ) : (
          'Source unavailable. The requirement is unknown.'
        )}
      </div>
    );
  const title = source.title || source.item;
  return (
    <div className="min-w-0 space-y-2 [overflow-wrap:anywhere]">
      {source.passage ? (
        <blockquote className="whitespace-pre-wrap text-base leading-relaxed">
          <MarkedText text={source.passage} ranges={marks?.map(([start, end]) => [start, end])} />
        </blockquote>
      ) : (
        <Muted className="flex items-center gap-2">
          <FileQuestion aria-hidden className="size-4" />
          Passage no longer present.
        </Muted>
      )}
      <div className="flex flex-wrap items-center gap-x-3 text-xs text-muted-foreground">
        <Button
          variant="link"
          size="sm"
          title={source.snapshot}
          className="min-w-0 max-w-full gap-1.5 px-0 text-xs transition-colors has-[>svg]:px-0"
          onClick={() => onSelect(source.snapshot)}
        >
          <BookOpen aria-hidden className="size-3.5" />
          <span className="truncate">{title}</span>
          {source.paragraph && (
            <span className="font-normal text-muted-foreground">#{source.paragraph}</span>
          )}
        </Button>
        <time dateTime={source.fetched} className="tabular-nums">
          {source.fetched.replace('T', ' ')}
        </time>
        {/^https?:\/\//i.test(source.url) && (
          <ExternalLink
            href={source.url}
            className="inline-flex min-h-8 items-center gap-1 rounded-sm underline-offset-4 hover:text-foreground hover:underline focus-visible:ring-2 focus-visible:ring-ring"
          >
            Open original
            <ArrowUpRight aria-hidden className="size-3.5" />
          </ExternalLink>
        )}
      </div>
      <details className="group text-xs text-muted-foreground">
        <summary className="flex w-fit max-w-full cursor-pointer list-none items-center gap-1 rounded-sm hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
          <ChevronRight aria-hidden className="size-3.5 shrink-0 group-open:rotate-90" />
          <span className="truncate">
            {source.revision
              ? `Revision ${source.revision.length > 16 ? `${source.revision.slice(0, 12)}...` : source.revision}`
              : 'Snapshot details'}
          </span>
        </summary>
        <div className="mt-2 space-y-1 break-all border-l pl-4">
          <p>
            {source.source} / {source.item}
          </p>
          <p>{source.snapshot}</p>
          {source.revision && <p>{source.revision}</p>}
        </div>
      </details>
    </div>
  );
}
