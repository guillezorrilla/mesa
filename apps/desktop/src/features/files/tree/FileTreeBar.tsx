import { FoldVertical, LocateFixed, Plus, RefreshCw } from 'lucide-react';
import type { RefObject } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import type { FileTreeState } from './useFileTree';

/** The line over the tree: the filter by name, then reveal, join folders, new file and refresh. */
export function FileTreeBar(props: {
  tree: FileTreeState;
  inputRef: RefObject<HTMLInputElement | null>;
  busy: boolean;
  onReveal?: () => void;
  onCreate: () => void;
  /** Enter: opens `path:line`, or else the first file found. */
  onGo: () => void;
  /** Cmd+Enter: searches the contents for what is typed. */
  onSearch?: () => void;
}) {
  const { tree, inputRef } = props;
  return (
    <form
      className="flex shrink-0 items-center gap-0.5 p-2"
      onSubmit={(event) => {
        event.preventDefault();
        props.onGo();
      }}
    >
      <Input
        ref={inputRef}
        type="search"
        aria-label="Go to file and line"
        title={`Filter by name. Enter opens the first file or path:line${props.onSearch ? ', Cmd+Enter searches contents' : ''}`}
        size="sm"
        className="mr-1 flex-1 bg-background dark:bg-background"
        value={tree.filter}
        onChange={(event) => tree.setFilter(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape' && tree.filter) tree.setFilter('');
          if (!props.onSearch || event.key !== 'Enter' || !(event.metaKey || event.ctrlKey)) return;
          event.preventDefault();
          props.onSearch();
        }}
        placeholder="Filter by name"
      />
      <IconButton
        label="Reveal open file"
        icon={LocateFixed}
        disabled={!props.onReveal}
        onClick={props.onReveal}
      />
      <IconButton
        label="Join folders that hold only a folder"
        icon={FoldVertical}
        active={tree.join}
        onClick={tree.toggleJoin}
      />
      <IconButton label="Create file" icon={Plus} disabled={props.busy} onClick={props.onCreate} />
      <IconButton label="Refresh files" icon={RefreshCw} onClick={() => void tree.refresh()} />
    </form>
  );
}
