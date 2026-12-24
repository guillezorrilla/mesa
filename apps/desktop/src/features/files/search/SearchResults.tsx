import type { KeyboardEvent } from 'react';
import { Muted } from '@/components/text/Muted';
import { useToggleSet } from '@/lib/useToggleSet';
import { moveListFocus } from '../browse/listKeys';
import type { FileTarget } from '../tabs/tab';
import type { OpenWay } from '../useOpenFile';
import { SearchFileRow } from './SearchFileRow';
import { SearchHitRow } from './SearchHitRow';
import type { FileSearchState } from './useFileSearch';

const some = (count: number, one: string) =>
  `${count.toLocaleString('en-US')} ${one}${count === 1 ? '' : 's'}`;

/** The lines found under their files, each file foldable, or what to say with none. */
export function SearchResults(props: {
  search: FileSearchState;
  onOpen: (target: FileTarget, way?: OpenWay) => void;
  fontSize: number;
}) {
  const { terms, found, error, foundIn, searching } = props.search;
  const [folded, toggle] = useToggleSet();
  if (!found) {
    const waits = !terms.query.trim();
    return (
      waits &&
      !error && (
        <Muted size="xs" className="px-3 py-1">
          Type to search the text of every file git knows about.
        </Muted>
      )
    );
  }
  if (!found.files.length)
    return (
      !searching && (
        <Muted size="xs" className="px-3 py-1">
          Nothing found in {foundIn || 'all folders'}.
        </Muted>
      )
    );
  return (
    <>
      <Muted size="xs" role="status" className="shrink-0 px-3 pb-1.5">
        {some(found.total, 'line')} in {some(found.files.length, 'file')}
        {found.cut > 0 && `, the last ${found.cut.toLocaleString('en-US')} not shown`}
      </Muted>
      <div
        role="tree"
        aria-label="File search results"
        className="min-h-0 flex-1 overflow-auto px-1 pb-2"
        style={{ fontSize: props.fontSize }}
        onKeyDown={(event: KeyboardEvent) => {
          const row = (event.target as Element).closest('button[data-file-row]');
          if (row) moveListFocus(event, row);
        }}
      >
        {found.files.map(({ path, hits }, index) => (
          <div key={path} role="none">
            <SearchFileRow
              path={path}
              count={hits.length}
              open={!folded.has(path)}
              tabStop={index === 0}
              onToggle={() => toggle(path)}
            />
            {!folded.has(path) &&
              hits.map((hit) => (
                <SearchHitRow
                  key={hit.line}
                  hit={hit}
                  onOpen={(way) =>
                    props.onOpen(
                      { path, line: hit.line, column: hit.column, length: hit.length },
                      way,
                    )
                  }
                />
              ))}
          </div>
        ))}
      </div>
    </>
  );
}
