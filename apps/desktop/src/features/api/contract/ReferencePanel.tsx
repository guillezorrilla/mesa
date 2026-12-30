import { useEffect, useRef, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Input } from '@/components/ui/input';
import { useCopyText } from '@/lib/calls/useCopyText';
import { Operation } from './Operation';

/** The exported reference as it reads, searchable. `find` starts it at one operation. */
export function ReferencePanel({ docs, find }: { docs: string; find: string }) {
  const [search, setSearch] = useState<string>();
  const field = useRef<HTMLInputElement>(null);
  const copy = useCopyText();
  // The row that asked for this operation is gone, so the keyboard moves here.
  useEffect(() => {
    if (find) field.current?.focus();
  }, [find]);
  const query = (search ?? find).trim().toLowerCase();
  const [intro = '', ...operations] = docs.split('\n## ');
  const matches = operations.filter((section) =>
    find && search === undefined
      ? section.split('\n', 1)[0] === `\`${find}\``
      : section.toLowerCase().includes(query),
  );
  return (
    <>
      <Input
        ref={field}
        type="search"
        onKeyDown={(event) => {
          if (event.key === 'Enter') event.preventDefault();
        }}
        aria-label="Search documentation"
        placeholder="Search routes, methods or response codes"
        value={search ?? find}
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
        <article className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4">
          <MarkdownView text={intro} wrap />
          {matches.map((section) => {
            const [heading = '', ...body] = section.split('\n');
            return (
              <section
                key={heading}
                className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2 border-t pt-4"
              >
                <h2>
                  <Operation route={heading.replaceAll('`', '')} />
                </h2>
                <MarkdownView
                  text={body.join('\n')}
                  wrap
                  onCopyCode={(code) => void copy(code, 'Example')}
                />
              </section>
            );
          })}
        </article>
      )}
    </>
  );
}
