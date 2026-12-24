import { List, ListTree, PanelLeft } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import type { DiffStackState } from './useDiffStack';

/** Shows or hides a diff's file list. */
export function ListToggle({ stack }: { stack: DiffStackState }) {
  return (
    <IconButton
      label={stack.listShown ? 'Hide file list' : 'Show file list'}
      icon={PanelLeft}
      active={stack.listShown}
      onClick={stack.toggleList}
    />
  );
}

/** The files in their folders, or flat. */
export function TreeToggle(props: { tree: boolean; onToggle: () => void }) {
  return (
    <IconButton
      label={props.tree ? 'Flat file list' : 'Folder tree'}
      icon={props.tree ? List : ListTree}
      size="icon-xs"
      onClick={props.onToggle}
    />
  );
}
