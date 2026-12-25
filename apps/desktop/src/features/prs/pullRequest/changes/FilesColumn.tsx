import type { PrDetail } from '@mesa/core';
import { PanelLeft } from 'lucide-react';
import { type Ref, useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import type { DiffFile } from '@/features/git/diff/diffFiles';
import { DiffFileList } from '@/features/git/diff/fileList/DiffFileList';
import { diffTree } from '@/features/git/diff/fileList/diffTree';
import { TreeToggle } from '@/features/git/diff/stack/ListToggles';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';

/** The changed files, with a search over their paths; their counts alone while there is no diff. */
export function FilesColumn(props: {
  /** The files as the provider counts them. */
  files: PrDetail['files'];
  stack: DiffStackState;
  /** The search, for the key that goes to it. */
  search: Ref<HTMLInputElement>;
  notesOn: (path: string) => number;
  /** The files to mark as new since my review. */
  fresh?: ReadonlySet<string>;
  onHide: () => void;
  /** The file being read. */
  current?: DiffFile;
  onShow: (key: string) => void;
  onOpenFile: (file: DiffFile) => void;
}) {
  const { files, stack, search } = props;
  const [query, setQuery] = useState('');
  const asked = query.trim().toLowerCase();
  const has = ({ path }: { path: string }) => path.toLowerCase().includes(asked);
  const found = stack.files.filter(has);
  const counted = files.filter(has);
  const read = stack.files.length > 0;
  return (
    <>
      <div className="flex h-10 shrink-0 items-center border-b pr-1.5 pl-3">
        <h2 className="mr-auto font-medium text-[13px]">
          Files{' '}
          <span className="font-normal text-muted-foreground tabular-nums">
            {read ? stack.files.length : files.length}
          </span>
        </h2>
        <TreeToggle tree={Boolean(stack.tree)} onToggle={stack.toggleTree} />
        <IconButton label="Hide files" icon={PanelLeft} size="icon-xs" onClick={props.onHide} />
      </div>
      <div className="flex shrink-0 p-2 pb-1">
        <FilterField
          ref={search}
          label="Search files"
          placeholder="Search files"
          value={query}
          onChange={setQuery}
          hint={<Kbd>T</Kbd>}
        />
      </div>
      {!(read ? found : counted).length ? (
        <Muted size="xs" className="px-3 py-2">
          {asked ? 'No file matches.' : 'No changed files.'}
        </Muted>
      ) : read ? (
        <DiffFileList
          files={found}
          tree={stack.tree && (asked ? diffTree(found) : stack.tree)}
          found={asked !== ''}
          current={props.current}
          notesOn={props.notesOn}
          fresh={props.fresh}
          onShow={props.onShow}
          onOpenFile={props.onOpenFile}
        />
      ) : (
        <ul aria-label="Changed files" className="min-h-0 flex-1 overflow-y-auto py-1 text-xs">
          {counted.map((file) => (
            <li key={file.path} className="flex items-center gap-2 px-3 py-1">
              <span title={file.path} className="min-w-0 flex-1 truncate">
                {file.path}
              </span>
              <Stat added={file.additions} removed={file.deletions} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
