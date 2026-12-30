import type { ApiCollection, ApiEnvironment } from '@mesa/core/browser';

type Item = ApiCollection | ApiEnvironment;

// Compare in memory. Only field names, never values, reach the review.
export function ImportDiff({
  item,
  target,
  requestIds,
}: {
  item: Item;
  target: Item;
  requestIds: Record<string, string>;
}) {
  const changes: string[] = [];
  if (item.name !== target.name) changes.push(`Name changes from ${target.name} to ${item.name}`);
  const variables = new Map(target.variables.map((v) => [v.key, v]));
  for (const v of item.variables) {
    const prior = variables.get(v.key);
    variables.delete(v.key);
    if (!prior) changes.push(`Incoming variable: ${v.key}`);
    else if (JSON.stringify(v) !== JSON.stringify(prior))
      changes.push(`Changed variable: ${v.key}`);
  }
  for (const key of variables.keys()) changes.push(`Local variable only: ${key}`);
  if ('requests' in item && 'requests' in target) {
    if (item.description !== target.description) changes.push('Description changed');
    if (Object.keys(target.authorization ?? {}).length)
      changes.push('Local authorization rules will be lost on replacement');
    const local = new Map(target.requests.map((r, index) => [r.id, { request: r, index }]));
    let last = -1;
    let reordered = false;
    for (const request of item.requests) {
      const match = local.get(requestIds[request.id] ?? '');
      if (!match) {
        changes.push(`No shared ID: ${request.name}`);
        continue;
      }
      if (match.index < last) reordered = true;
      last = match.index;
      const prior = match.request;
      local.delete(prior.id);
      const fields = (Object.keys({ ...prior, ...request }) as (keyof typeof request)[]).filter(
        (key) => key !== 'id' && JSON.stringify(prior[key]) !== JSON.stringify(request[key]),
      );
      if (fields.length) changes.push(`${prior.name}: changed ${fields.join(', ')}`);
    }
    if (reordered) changes.push('Request order changed. Replace changes the default run order.');
    for (const { request } of local.values())
      changes.push(`Local request without a matching ID: ${request.name}`);
  }
  return (
    <>
      <p className="text-xs text-muted-foreground">
        {changes.length
          ? 'Only Replace removes local fields. Values stay hidden.'
          : 'No differences in requests or variables.'}
      </p>
      <ol className="max-h-44 list-decimal overflow-auto pl-5 text-xs">
        {changes.map((change, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: Immutable preview rows can have identical labels.
          <li key={i}>{change}</li>
        ))}
      </ol>
    </>
  );
}
