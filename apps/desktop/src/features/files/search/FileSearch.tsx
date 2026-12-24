import { useEffect, useRef } from 'react';
import { ReadingBar } from '@/components/status/ReadingBar';
import type { FileTarget } from '../tabs/tab';
import type { OpenWay } from '../useOpenFile';
import { SearchFields } from './SearchFields';
import { SearchResults } from './SearchResults';
import { type FileAsked, useFileSearch } from './useFileSearch';

/** The Search panel: the lines of a checkout's files that hold a text, grouped by file. */
export function FileSearch(props: {
  project: string;
  checkout?: string;
  /** Each new one takes the keyboard, with its text and folder in the fields. */
  asked?: FileAsked;
  onOpen: (target: FileTarget, way?: OpenWay) => void;
  /** The profile's file tree text size in px. */
  fontSize: number;
}) {
  const { asked } = props;
  const search = useFileSearch(props);
  const field = useRef<HTMLInputElement>(null);
  // Coming back to the panel runs this again: only a new one moves the keyboard.
  const taken = useRef<FileAsked>(undefined);
  useEffect(() => {
    if (!asked || taken.current === asked) return;
    taken.current = asked;
    field.current?.focus();
    field.current?.select();
  }, [asked]);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchFields search={search} inputRef={field} />
      {search.searching && <ReadingBar label="Searching the files" />}
      <SearchResults search={search} fontSize={props.fontSize} onOpen={props.onOpen} />
    </div>
  );
}
