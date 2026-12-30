import { useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Input } from '@/components/ui/input';

export function ReferencePanel({ docs }: { docs: string }) {
  const [search, setSearch] = useState('');
  const query = search.trim().toLowerCase();
  const [intro, ...operations] = docs.split('\n## ');
  const matches = operations.filter((section) => section.toLowerCase().includes(query));
  return (
    <>
      <Input
        type="search"
        onKeyDown={(event) => {
          if (event.key === 'Enter') event.preventDefault();
        }}
        aria-label="Search documentation"
        placeholder="Search routes, methods or response codes"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      {query && (
        <p role="status" className="text-xs text-muted-foreground">
          Showing {matches.length} of {operations.length} operations. Export includes all
          operations.
        </p>
      )}
      {query && !matches.length ? (
        <CenteredState message="No matching operations" />
      ) : (
        <article className="grid min-w-0 gap-3 rounded-md border bg-background p-4">
          <MarkdownView text={query ? [intro, ...matches].join('\n## ') : docs} wrap />
        </article>
      )}
    </>
  );
}
