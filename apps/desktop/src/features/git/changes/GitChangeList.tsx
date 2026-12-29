import { ChevronDown, ChevronRight } from 'lucide-react';
import { type KeyboardEvent, useRef } from 'react';
import { CountPill } from '@/components/figures/CountPill';
import { useTextSizes } from '@/lib/calls/useTextSizes';
import { useToggleSet } from '@/lib/useToggleSet';
import type { DiffFile } from '../diff/diffFiles';
import { diffTree } from '../diff/fileList/diffTree';
import { PathTree } from '../diff/fileList/PathTree';
import { treeKeys, treeRow } from '../diff/fileList/treeKeys';
import { useShownRow } from '../diff/fileList/useShownRow';
import { type ChangeActions, ChangeRow } from './ChangeRow';
import type { GitEntry, GitSection } from './gitChanges';
import { byPath } from './listOrder';

/** The Staged and Changes sections, in folders or flat, with staging per row and per section. */
export function GitChangeList(
  props: ChangeActions & {
    sections: GitSection[];
    /** The files of the diff beside it, for their line counts. */
    files: DiffFile[];
    tree: boolean;
    /** The file in view. */
    current: DiffFile | undefined;
    /** Enter on a file. */
    onOpenFile?: ((file: DiffFile, event: KeyboardEvent) => void) | undefined;
  },
) {
  const { sections, files, tree, current, onOpenFile, ...actions } = props;
  const { tree: fontSize } = useTextSizes();
  const list = useRef<HTMLElement>(null);
  useShownRow(list, current?.key);
  const [closed, toggle] = useToggleSet();
  const fileOf = (key: string) => files.find((file) => file.key === key);
  const row = (entry: GitEntry, indent?: number) => (
    <ChangeRow
      {...actions}
      entry={entry}
      file={fileOf(entry.key)}
      indent={indent}
      current={entry.key === current?.key}
    />
  );
  return (
    <section
      ref={list}
      aria-label="Changed files"
      className="min-h-28 flex-1 overflow-y-auto"
      style={{ fontSize }}
      onKeyDown={(event) =>
        treeKeys(event, (key, pressed) => {
          const file = fileOf(key);
          if (file) onOpenFile?.(file, pressed);
        })
      }
    >
      {sections.map(({ title, action, entries }) => {
        const open = !closed.has(title);
        const Chevron = open ? ChevronDown : ChevronRight;
        return (
          <div key={title}>
            <div className="flex items-center gap-2 px-3 py-1.5 text-sm font-medium">
              <button
                type="button"
                aria-expanded={open}
                className="flex items-center gap-2 text-muted-foreground hover:text-foreground"
                onClick={() => toggle(title)}
                {...treeRow()}
              >
                <Chevron aria-hidden className="size-4" />
                {title}
                <CountPill count={entries.length} />
              </button>
              <button
                type="button"
                className="ml-auto text-xs font-normal text-muted-foreground hover:text-foreground disabled:opacity-50"
                disabled={props.acting}
                onClick={() =>
                  props.onIndex(
                    action,
                    entries.map(({ path }) => path),
                  )
                }
              >
                {action === 'stage' ? 'Stage all' : 'Unstage all'}
              </button>
            </div>
            {open && (
              <ul className="pb-1">
                {tree ? (
                  <PathTree
                    tree={diffTree(entries)}
                    current={current?.path}
                    renderFile={(entry, indent) => row(entry, indent)}
                  />
                ) : (
                  byPath(entries).map((entry) => <li key={entry.key}>{row(entry)}</li>)
                )}
              </ul>
            )}
          </div>
        );
      })}
    </section>
  );
}
