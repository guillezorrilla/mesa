import type { FileSearch as Found } from '@mesa/core';
import { Folder, Search, X } from 'lucide-react';
import { type RefObject, useEffect, useEffectEvent, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { moveListFocus } from './listKeys';

/** What the tree asks to be searched for: a text, or a folder to search in. */
export type FileAsked = { query?: string; folder?: string };

/**
 * The Search pane: file names or contents through `files.search`, in the whole checkout or one
 * folder of it, each hit opening at its line.
 */
export function FileSearch(props: {
  project: string;
  checkout?: string;
  /** Each new one is searched for at once, in the contents; a folder alone waits for the words. */
  asked?: FileAsked;
  inputRef: RefObject<HTMLInputElement | null>;
  onOpen: (target: { path: string; line: number }) => void;
  /** The profile's file tree text size in px. */
  fontSize: number;
}) {
  const [query, setQuery] = useState('');
  const [mode, setMode] = useState<'name' | 'content'>('name');
  const [folder, setFolder] = useState('');
  const [found, setFound] = useState<Found>();
  const run = useRun();
  const { acting, act } = useAct();
  const search = (words = query, content = mode === 'content', inside = folder) =>
    act(async () => {
      const result = await run('files.search', {
        project: props.project,
        checkout: props.checkout,
        query: words,
        content,
        folder: inside,
      });
      if (result) setFound(result);
    });
  const take = useEffectEvent((asked: FileAsked) => {
    setMode('content');
    setFolder(asked.folder ?? '');
    if (asked.query === undefined) return;
    setQuery(asked.query);
    if (asked.query) void search(asked.query, true, asked.folder ?? '');
  });
  useEffect(() => {
    if (props.asked) take(props.asked);
  }, [props.asked]);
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
              onClick={() => props.onOpen({ path: hit.path, line: hit.line })}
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
