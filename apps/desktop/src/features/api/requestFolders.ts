import type { ApiRequest } from '@mesa/core/browser';

// Keep deep imported paths reachable in the narrow sidebar without unbounded recursion.
export function folderParts(folder: string) {
  const parts = [];
  for (const segment of folder.matchAll(/[^/]+/g)) {
    const name = segment[0].trim();
    if (!name) continue;
    if (parts.length === 5) {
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
