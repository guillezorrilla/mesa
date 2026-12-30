import type { ApiRequest } from '@mesa/core/browser';
import { Folder, FolderOpen } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { TreeFolderRow } from '@/components/lists/TreeFolderRow';
import { Button } from '@/components/ui/button';
import { useToggleSet } from '@/lib/useToggleSet';
import { methodColor } from './editor/methodColor';

const partsOf = (request: ApiRequest) =>
  request.folder
    .split('/')
    .map((part) => part.trim())
    .filter(Boolean);
const indent = (depth: number) => 8 + depth * 12;

/**
 * A collection's requests nested by their slash-delimited folder. A folder closes on a click, and
 * the selected request opens the folders it is in.
 */
export function RequestTree(props: {
  requests: ApiRequest[];
  selected?: ApiRequest;
  /** Shows every folder open, as for what a filter found; those closed come back closed after. */
  allOpen: boolean;
  onOpen: (request: ApiRequest) => void;
}) {
  const { selected } = props;
  const [closed, toggle, setClosed] = useToggleSet();
  const place = selected && JSON.stringify([selected.id, selected.folder]);
  const [shown, setShown] = useState(place);
  if (shown !== place) {
    setShown(place);
    const parts = selected ? partsOf(selected) : [];
    const around = parts.map((_, depth) => parts.slice(0, depth + 1).join('/'));
    setClosed((last) => new Set([...last].filter((path) => !around.includes(path))));
  }
  const rows = (requests: ApiRequest[], parent: string, depth: number): ReactNode => {
    const folders = new Map<string, ApiRequest[]>();
    const loose: ApiRequest[] = [];
    for (const request of requests) {
      const name = partsOf(request)[depth];
      if (name === undefined) loose.push(request);
      else folders.set(name, [...(folders.get(name) ?? []), request]);
    }
    return (
      <ul>
        {loose.map((request) => (
          <li key={request.id}>
            <Button
              size="sm"
              variant="ghost"
              className="w-full justify-start gap-2 aria-current:bg-picked"
              style={{ paddingLeft: indent(depth) }}
              aria-current={selected?.id === request.id}
              title={[...partsOf(request), request.name].join('/')}
              onClick={() => props.onOpen(request)}
            >
              <span
                className={
                  'w-10 shrink-0 truncate text-left font-mono text-[10px] font-semibold ' +
                  methodColor(request.method)
                }
              >
                {request.method}
              </span>
              <span className="truncate">{request.name}</span>
            </Button>
          </li>
        ))}
        {[...folders].map(([name, inside]) => {
          const path = parent ? `${parent}/${name}` : name;
          const expanded = props.allOpen || !closed.has(path);
          return (
            <li key={`${path}/`}>
              <TreeFolderRow
                name={name}
                expanded={expanded}
                indent={indent(depth)}
                icon={{ open: FolderOpen, closed: Folder }}
                trailing={inside.length}
                title={path}
                className="h-8 rounded-md pr-2 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
                onClick={() => toggle(path)}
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
