import { Folder, X } from 'lucide-react';
import type { RefObject } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SearchFlags } from '@/components/controls/SearchFlags';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import type { FileSearchState } from './useFileSearch';

/** What to search for, with its three flags in the field, and under it where. */
export function SearchFields(props: {
  search: FileSearchState;
  inputRef: RefObject<HTMLInputElement | null>;
}) {
  const { search, inputRef } = props;
  const { terms, change, error } = search;
  return (
    <div className="shrink-0 space-y-1.5 p-2">
      <div className="relative">
        <Input
          ref={inputRef}
          size="sm"
          aria-label="Search in files"
          aria-invalid={error !== undefined}
          placeholder="Search in files"
          className="bg-background pr-[84px] dark:bg-background"
          value={terms.query}
          onChange={(event) => change({ query: event.target.value })}
          // Again, for files changed since.
          onKeyDown={(event) => event.key === 'Enter' && change({})}
        />
        <div className="absolute inset-y-0 right-1 flex items-center gap-0.5">
          <SearchFlags
            value={{ case: terms.case, word: terms.word, regex: terms.regex }}
            onChange={(flag, on) => change({ [flag]: on })}
          />
        </div>
      </div>
      <ErrorLine className="px-1 text-xs">{error}</ErrorLine>
      <div className="relative">
        <Folder
          aria-hidden
          className="pointer-events-none absolute top-2 left-2 size-3.5 text-muted-foreground"
        />
        <Input
          size="sm"
          aria-label="Folders to search in"
          title="Folders or globs, with commas between; ! before one leaves it out: src, !*.test.ts"
          placeholder="All folders"
          className="h-[30px] border-transparent bg-transparent px-7 shadow-none dark:bg-transparent"
          value={terms.scope}
          onChange={(event) => change({ scope: event.target.value })}
        />
        {terms.scope && (
          <IconButton
            size="icon-xs"
            label="Search all folders"
            icon={X}
            className="absolute top-[3px] right-1"
            onClick={() => change({ scope: '' })}
          />
        )}
      </div>
    </div>
  );
}
