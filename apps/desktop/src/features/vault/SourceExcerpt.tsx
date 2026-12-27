import type { SourcePassage } from '@mesa/core';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';

export function SourceExcerpt({
  source,
  onSelect,
}: {
  source: SourcePassage | null;
  onSelect: (path: string) => void;
}) {
  if (!source) return <Muted size="xs">Source unavailable. The requirement is unknown.</Muted>;
  if (source.unavailable)
    return (
      <Muted size="xs" className="break-all">
        {source.snapshot} #{source.paragraph} is unavailable.
      </Muted>
    );
  return (
    <div className="min-w-0 space-y-1 text-sm [overflow-wrap:anywhere]">
      <blockquote className="whitespace-pre-wrap border-l-2 pl-3">
        {source.passage ?? 'Passage no longer present.'}
      </blockquote>
      <div className="flex flex-wrap items-center gap-x-2 text-xs">
        <Button
          variant="link"
          size="sm"
          title={source.snapshot}
          className="h-auto whitespace-normal p-0 text-left text-xs"
          onClick={() => onSelect(source.snapshot)}
        >
          {source.source} / {source.item} {source.paragraph && `#${source.paragraph}`}
        </Button>
        <Muted size="xs">{source.fetched.replace('T', ' ')}</Muted>
        {/^https?:\/\//i.test(source.url) && (
          <ExternalLink href={source.url}>Open original</ExternalLink>
        )}
      </div>
      {source.revision && (
        <Muted size="xs" className="truncate font-mono" title={source.revision}>
          Revision {source.revision}
        </Muted>
      )}
    </div>
  );
}
