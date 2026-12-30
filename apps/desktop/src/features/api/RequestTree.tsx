import type { ApiRequest } from '@mesa/core/browser';
import { Folder, FolderOpen } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { TreeFolderRow } from '@/components/lists/TreeFolderRow';
import { useFilteredGroups } from '@/components/lists/useFilteredGroups';
import { Button } from '@/components/ui/button';
import { methodColor } from './editor/methodColor';
import { folderParts, groupRequests } from './requestFolders';

const indent = (depth: number) => 4 + depth * 12;

/**
 * A collection's requests nested by their slash-delimited folder. A folder closes on a click, and
 * the selected request opens the folders it is in.
 */
export function RequestTree(props: {
  requests: ApiRequest[];
  selected?: ApiRequest;
  query: string;
  onOpen: (request: ApiRequest) => void;
}) {
  const { selected } = props;
  const { disclosure, reveal } = useFilteredGroups(props.query);
  const place = selected && JSON.stringify([selected.id, selected.folder]);
  const [shown, setShown] = useState(place);
  if (shown !== place) {
    setShown(place);
    const parts = selected ? folderParts(selected.folder) : [];
    const around = parts.map((_, depth) => parts.slice(0, depth + 1).join('/'));
    reveal(around);
  }
  const rows = (requests: ApiRequest[], parent: string, depth: number): ReactNode => {
    const folders = groupRequests(requests, (r) => folderParts(r.folder)[depth] ?? '');
    const loose = folders.get('') ?? [];
    folders.delete('');
    return (
      <ul>
        {loose.map((request) => (
          <li key={request.id}>
            <Button
              size="sm"
              variant="ghost"
              className="w-full justify-start gap-2 font-normal text-[13px] aria-current:bg-picked"
              style={{ paddingLeft: indent(depth) }}
              aria-current={selected?.id === request.id}
              title={[parent, request.name].filter(Boolean).join('/')}
              onClick={() => props.onOpen(request)}
            >
              <span
                className={
                  (request.client ? 'w-16 ' : 'w-12 ') +
                  'shrink-0 truncate text-right font-mono text-[11px] font-semibold ' +
                  methodColor(request.method)
                }
              >
                {request.client?.kind ?? request.method}
              </span>
              <span className="truncate">{request.name}</span>
            </Button>
          </li>
        ))}
        {[...folders].map(([name, inside]) => {
          const path = parent ? `${parent}/${name}` : name;
          const { open: expanded, toggle } = disclosure(path);
          return (
            <li key={`${path}/`}>
              <TreeFolderRow
                name={name}
                expanded={expanded}
                indent={indent(depth)}
                icon={{ open: FolderOpen, closed: Folder }}
                title={path}
                className="h-8 rounded-md pr-2 text-muted-foreground focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
                onClick={toggle}
              />
              {expanded && rows(inside, path, depth + 1)}
            </li>
          );
        })}
      </ul>
    );
  };
  return rows(props.requests, '', 0);
}
