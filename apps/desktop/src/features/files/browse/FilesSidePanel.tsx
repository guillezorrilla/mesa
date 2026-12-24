import { Folder, Search } from 'lucide-react';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';

const PANES = [
  ['files', 'Files', Folder],
  ['search', 'Search', Search],
] as const;

/**
 * The Files tab's left side: the Files and Search pane tabs over the pane shown. The other one stays
 * mounted, so its open folders, or its results, are there on coming back.
 */
export function FilesSidePanel(props: {
  pane: 'files' | 'search';
  onPane: (pane: 'files' | 'search') => void;
  /** At the end of the tabs' line. */
  trailing: ReactNode;
  files: ReactNode;
  search: ReactNode;
}) {
  return (
    <ListPane label="Project files" ownScroll className="bg-card">
      <div className="flex shrink-0 items-center border-b pr-2">
        <div className="flex flex-1" role="tablist">
          {PANES.map(([name, label, Icon]) => (
            <button
              key={name}
              type="button"
              role="tab"
              aria-selected={props.pane === name}
              className="-mb-px flex items-center gap-1.5 border-b-2 border-transparent px-4 py-2 text-sm text-muted-foreground hover:text-foreground aria-selected:border-state-working aria-selected:text-foreground"
              onClick={() => props.onPane(name)}
            >
              <Icon aria-hidden className="size-4" />
              {label}
            </button>
          ))}
        </div>
        {props.trailing}
      </div>
      {PANES.map(([name]) => (
        <div key={name} hidden={props.pane !== name} className="flex min-h-0 flex-1 flex-col">
          {props[name]}
        </div>
      ))}
    </ListPane>
  );
}
