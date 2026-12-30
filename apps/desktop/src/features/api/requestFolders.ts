import type { ApiRequest } from '@mesa/core/browser';

const maxParents = 5;

// Keep deep imported paths reachable in the narrow sidebar without unbounded recursion.
export function folderParts(folder: string) {
  const parts = [];
  for (const segment of folder.matchAll(/[^/]+/g)) {
    const name = segment[0].trim();
    if (!name) continue;
    if (parts.length === maxParents) {
      parts.push(folder.slice(segment.index).trim());
      break;
    }
    parts.push(name);
  }
  return parts;
}

/** Insertion order, with loose requests first. Append once per request at each level. */
export function groupRequests(requests: ApiRequest[], folderOf: (r: ApiRequest) => string) {
  const groups = new Map<string, ApiRequest[]>([['', []]]);
  for (const request of requests) {
    const name = folderOf(request);
    const group = groups.get(name);
    if (group) group.push(request);
    else groups.set(name, [request]);
  }
  if (!groups.get('')?.length) groups.delete('');
  return groups;
}

// Use the exact saved path when selecting a run or an authorization scope.
export function requestFolders(requests: ApiRequest[]) {
  const folders = new Set<string>();
  for (const { folder } of requests) {
    let end = folder.indexOf('/');
    for (let depth = 0; end >= 0 && depth < maxParents; depth++) {
      if (end) folders.add(folder.slice(0, end));
      end = folder.indexOf('/', end + 1);
    }
    if (folder) folders.add(folder);
  }
  return [...folders];
}
