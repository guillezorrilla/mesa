import { Folder, Search, X } from 'lucide-react';
import type { RefObject } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { type OpenWay, wayOf } from '../useOpenFile';
import { moveListFocus } from './listKeys';
import { type FileAsked, useFileSearch } from './useFileSearch';

/**
 * The Search pane: file names or contents through `files.search`, in the whole checkout or one
 * folder of it, each hit opening at its line.
 */
export function FileSearch(props: {
  project: string;
  checkout?: string;
  /** What it opens on: a text is searched for at once, in the contents; a folder waits for one. */
  asked?: FileAsked;
  inputRef: RefObject<HTMLInputElement | null>;
  onOpen: (target: { path: string; line?: number }, way?: OpenWay) => void;
  /** The profile's file tree text size in px. */
  fontSize: number;
}) {
  const { query, setQuery, mode, setMode, folder, setFolder, found, acting, search } =
    useFileSearch(props);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <form
        className="shrink-0 space-y-2 p-3"
        onSubmit={(event) => {
          event.preventDefault();
          void search();
        }}
      >
        <div className="flex gap-1">
          <Input
            ref={props.inputRef}
            aria-label="Search files"
            className="h-8 border-0 bg-background text-sm dark:bg-background"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search in files..."
          />
          <Button
            type="submit"
            variant="ghost"
            size="icon-sm"
            aria-label="Run file search"
            disabled={!query.trim() || acting}
          >
            <Search aria-hidden />
          </Button>
        </div>
        <NativeSelect
          aria-label="File search mode"
          className="h-8"
          value={mode}
          onChange={(event) => setMode(event.target.value as 'name' | 'content')}
        >
          <NativeSelectOption value="name">Filenames</NativeSelectOption>
          <NativeSelectOption value="content">Contents</NativeSelectOption>
        </NativeSelect>
        {folder && (
          <button
            type="button"
            aria-label={`Search the whole checkout, not only ${folder}`}
            title={folder}
            className="flex max-w-full items-center gap-1.5 rounded-md bg-accent px-2 py-1 text-xs hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            onClick={() => setFolder('')}
          >
            <Folder aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="truncate">In {folder}</span>
            <X aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </button>
        )}
      </form>
      {found && (
        <section
          className="min-h-0 flex-1 space-y-0.5 overflow-auto px-2 pb-2"
          style={{ fontSize: props.fontSize }}
          aria-label="File search results"
        >
          <Muted size="xs" className="px-2">
            {found.hits.length} {found.hits.length === 1 ? 'match' : 'matches'}
          </Muted>
          {found.hits.map((hit) => (
            <button
              key={`${hit.path}:${hit.line}`}
              data-file-row
              type="button"
              onKeyDown={moveListFocus}
              className="block w-full rounded-md px-2 py-1 text-left hover:bg-accent/60 focus-visible:outline-2 focus-visible:outline-ring"
              // A name has no line in the file, which then opens as what it is.
              onClick={(event) =>
                props.onOpen(
                  { path: hit.path, line: found.mode === 'content' ? hit.line : undefined },
                  wayOf(event),
                )
              }
            >
              <span className="font-mono">
                {hit.path}:{hit.line}
              </span>
              <span className="block truncate text-muted-foreground">{hit.preview}</span>
            </button>
          ))}
          {found.truncated && (
            <Muted size="xs" className="px-2">
              Showing the first 100 matches or 1,500 entries.
            </Muted>
          )}
        </section>
      )}
    </div>
  );
}
