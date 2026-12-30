import type {
  ApiCollection,
  ApiEnvironment,
  ApiImport,
  ApiPlanInput,
  ApiPlanRow,
  ApiReconciled,
  ApiWorkspace,
} from '@mesa/core/browser';
import { type Preview, requestOutcomes } from './inventory';

export type Choices = Pick<ApiPlanInput, 'all' | 'choices'>;
export type ImportReport = ReturnType<typeof review>['report'];
export type Migration = { workspace: ApiWorkspace; draft: ApiImport; report: ImportReport };

// Classify the whole export before a user can separate a credential reference and its value.
// Only mutate fresh CLI previews, never a workspace, session draft or previously reviewed file.
export function protectBatch(files: Preview[]) {
  const keys = new Set(files.flatMap((f) => f.data?.credentialVariables ?? []));
  if (!keys.size || files.length < 2) return files;
  for (const { data } of files) {
    if (!data) continue;
    let cleared = false;
    // Collection variables are private to their own collection and checked during parsing.
    for (const group of data.environments) {
      for (const row of group.variables) {
        if (!row.value || !keys.has(row.key.trim())) continue;
        if (/^(?:(?:Basic|Bearer) +)?\{\{[^{}]+\}\}$/i.test(row.value.trim())) continue;
        row.value = '';
        row.enabled = false;
        cleared = true;
      }
    }
    if (cleared)
      data.warnings.push(
        'Cleared variables used for credentials in this export. Relink them locally.',
      );
  }
  return files;
}

export const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;

function inventory({
  collections,
  environments,
}: Pick<ApiWorkspace, 'collections' | 'environments'>) {
  return {
    collections: collections.map(({ id, postmanId, name, requests, variables }) => ({
      id,
      postmanId,
      name,
      variables: variables.map(({ key }) => ({ key })),
      requests: requests.map(({ id, postmanId, name, folder }) => ({
        id,
        postmanId,
        name,
        folder,
      })),
    })),
    environments: environments.map(({ id, postmanId, name, variables }) => ({
      id,
      postmanId,
      name,
      variables: variables.map(({ key }) => ({ key })),
    })),
  };
}

export function planInput(
  files: Preview[],
  workspace: ApiWorkspace,
  choices: Choices,
): ApiPlanInput {
  return {
    workspace: inventory(workspace),
    incoming: inventory({
      collections: files.flatMap((f) => f.data?.collections ?? []),
      environments: files.flatMap((f) => f.data?.environments ?? []),
    }),
    ...choices,
  };
}

// The core chooses only non-conflicting additions. Start from the local draft so its
// authorization, request edits, tests and source remain intact.
function merge(
  draft: ApiImport,
  target: ApiCollection | ApiEnvironment,
  item: ApiCollection | ApiEnvironment,
  additions: NonNullable<ApiPlanRow['additions']>,
) {
  const positions = new Set(additions.variables);
  const fresh = item.variables.filter((_, i) => positions.has(i));
  const variables = [...target.variables, ...fresh];
  if ('requests' in target && 'requests' in item) {
    const ids = new Set(additions.requests);
    const requests = item.requests.filter((r) => ids.has(r.id));
    if (requests.length || fresh.length)
      draft.collections.push({ ...target, variables, requests: [...target.requests, ...requests] });
  } else if (fresh.length) draft.environments.push({ ...target, variables });
}

export function review(
  files: Preview[],
  workspace: ApiWorkspace,
  plan: ApiPlanRow[],
  reconciled: ReadonlyMap<string, ApiReconciled> = new Map(),
) {
  const draft: ApiImport = { collections: [], environments: [], warnings: [] };
  const byId = new Map(plan.map((row) => [row.id, row]));
  let unsupported = 0;
  let requests = 0;
  const details: string[] = [];
  let missing = 0;
  let requiresAccess = 0;
  let inert = 0;
  let skippedResources = 0;
  const groups = files.map(({ file, data, error, references, sourceNumber }) => {
    for (const ref of references ?? []) {
      if (ref.status === 'Missing') missing++;
      if (ref.status === 'Requires access') requiresAccess++;
      if (ref.status === 'Unsupported') unsupported++;
    }
    const warnings = data?.warnings ?? [];
    draft.warnings.push(...warnings);
    // Older previews also listed these resource rows as unsupported.
    const omissions = Object.entries(data?.unsupported ?? {})
      .filter(([kind]) => kind !== 'Disabled scripts' && kind !== 'Authentication settings')
      .map(([kind, n]) => {
        unsupported += n;
        return `${kind} (${n})`;
      });
    const items: (ApiCollection | ApiEnvironment)[] = data
      ? [...data.collections, ...data.environments]
      : [];
    let access = 0;
    const rows = items.map((item) => {
      const row = byId.get(item.id);
      if (!row) throw new Error('Incomplete import plan. Preview again.');
      const { action, name, targetId, requestIds } = row;
      if (data?.handoff && action === 'replace')
        throw new Error('Handoffs can only be copied, merged or skipped.');
      const handoff = data?.handoff && action === 'merge' ? reconciled.get(item.id) : undefined;
      const accepted = handoff?.changes.filter((c) => c.accepted);
      const local: (ApiCollection | ApiEnvironment)[] =
        'requests' in item ? workspace.collections : workspace.environments;
      const target = local.find((old) => old.id === targetId);
      if (action === 'replace' && !target)
        throw new Error('The import destination changed. Preview again.');
      if (data?.handoff && action === 'merge') {
        if (!target || !handoff) throw new Error('Incomplete merge plan. Preview again.');
        if (accepted?.length) draft.collections.push(handoff.collection);
        requests += accepted?.filter((c) => c.subject === 'request').length ?? 0;
      } else if (action === 'merge') {
        if (!target || !row.additions) throw new Error('Incomplete merge plan. Preview again.');
        merge(draft, target, item, row.additions);
        requests += row.additions.requests.length;
      } else if (action !== 'skip') {
        const id = action === 'replace' && target ? target.id : item.id;
        if ('requests' in item) {
          requests += item.requests.length;
          const incoming =
            action === 'replace'
              ? item.requests.map((r) =>
                  Object.hasOwn(requestIds, r.id) ? { ...r, id: requestIds[r.id] ?? r.id } : r,
                )
              : item.requests;
          draft.collections.push({ ...item, id, name, requests: incoming });
        } else draft.environments.push({ ...item, id, name });
      }
      const unchanged = accepted
        ? !accepted.length
        : row.additions && !row.additions.requests.length && !row.additions.variables.length;
      const outcome = unchanged ? 'skip' : action;
      const outcomes =
        'requests' in item
          ? requestOutcomes(
              item,
              accepted
                ? new Set(accepted.map((c) => c.id))
                : row.additions && new Set(row.additions.requests),
              outcome === 'skip',
            )
          : undefined;
      access += outcomes?.filter((r) => r.status === 'Imported' && r.authorization).length ?? 0;
      return { ...row, item, target, outcome, outcomes, changes: handoff?.changes };
    });
    const keepsMarkers = rows.some((r) => r.action === 'replace' || r.action === 'copy');
    const resources = data?.resources?.map(({ kind, scope, status }, i) => ({
      position: i + 1,
      kind,
      scope,
      status: !keepsMarkers && status === 'Preserved inertly' ? 'Skipped' : status,
    }));
    const markers = resources?.filter((r) => r.kind === 'Disabled script marker').length ?? 0;
    // Count inherited authorization once. Only fall back to blocked requests without a source row.
    requiresAccess += resources?.filter((r) => r.status === 'Requires access').length || access;
    for (const resource of resources ?? []) {
      if (resource.status === 'Preserved inertly') inert++;
      if (resource.status === 'Skipped') skippedResources++;
    }
    const markerNote = markers
      ? `Disabled scripts (${markers}) ${keepsMarkers ? 'preserved inertly' : 'skipped'}`
      : '';
    details.push(
      [
        file,
        error,
        ...rows.map((r) => `${r.outcome} ${r.name}`),
        ...omissions,
        markerNote,
        warnings.join(' '),
      ]
        .filter(Boolean)
        .join('\n'),
    );
    return {
      file,
      rows,
      warnings,
      omissions,
      error,
      data,
      references,
      sourceNumber,
      resources,
      keepsMarkers,
      markers,
    };
  });
  const failed = files.filter((f) => f.error).length;
  const actions = groups.flatMap((g) => g.rows.map((r) => r.outcome));
  const merged = actions.filter((a) => a === 'merge').length;
  const replaced = actions.filter((a) => a === 'replace').length;
  const skipped = actions.filter((a) => a === 'skip').length;
  const copied = actions.length - replaced - skipped - merged;
  const counts = [
    count(draft.collections.length, 'collection'),
    count(requests, 'request'),
    count(draft.environments.length, 'environment'),
    `${copied} copied`,
    ...(merged ? [`${merged} merged`] : []),
    `${replaced} replaced`,
    `${skipped} skipped`,
    `${unsupported} unsupported`,
    `${failed} failed`,
    ...(inert ? [`${inert} preserved inertly`] : []),
    ...(skippedResources ? [`${count(skippedResources, 'resource')} skipped`] : []),
    ...(missing ? [`${missing} missing`] : []),
    ...(requiresAccess
      ? [`${requiresAccess} require${requiresAccess === 1 ? 's' : ''} access`]
      : []),
  ].join(', ');
  // File paths, labels and error details stay in the local review only.
  const entries = groups.map(
    (
      { error, rows, omissions, references, sourceNumber, markers, resources, keepsMarkers },
      index,
    ) => ({
      entry: sourceNumber ?? index + 1,
      destination: 1,
      failed: !!error,
      status: error ? 'Unsupported' : undefined,
      unsupported: omissions,
      references,
      resources,
      disabledScriptMarkers: markers
        ? {
            count: markers,
            status: keepsMarkers ? 'Preserved inertly' : 'Skipped',
          }
        : undefined,
      items: rows.map(({ item, outcome, matchKind, additions, outcomes }) => ({
        action: outcome,
        status: outcome === 'skip' ? 'Skipped' : 'Imported',
        matchKind,
        kind: 'requests' in item ? 'collection' : 'environment',
        variables: outcome === 'skip' ? 0 : (additions?.variables.length ?? item.variables.length),
        requests: outcomes?.filter((r) => r.status === 'Imported').length,
        requestOutcomes: outcomes,
      })),
    }),
  );
  return { draft, groups, failed, replaced, report: { counts, details, entries } };
}

// Include failures and skipped files even when a destination has no edits to undo.
export function batchReport(items: Migration[]): ImportReport {
  return {
    counts: items
      .map(({ report }, index) =>
        items.length > 1 ? `Destination ${index + 1}: ${report.counts}` : report.counts,
      )
      .join(' / '),
    details: items.flatMap(({ workspace, report }) =>
      report.details.map((line) => `${workspace.name}: ${line}`),
    ),
    entries: items
      .flatMap(({ report }, i) => report.entries.map((row) => ({ ...row, destination: i + 1 })))
      .sort((a, b) => a.entry - b.entry),
  };
}
