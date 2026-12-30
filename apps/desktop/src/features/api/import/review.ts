import type {
  ApiCollection,
  ApiEnvironment,
  ApiImport,
  ApiImportMember,
  ApiPlanInput,
  ApiPlanRow,
  ApiWorkspace,
} from '@mesa/core/browser';

export type Preview = ApiImportMember & { definition?: string; snapshot?: string };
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

export function review(files: Preview[], workspace: ApiWorkspace, plan: ApiPlanRow[]) {
  const draft: ApiImport = { collections: [], environments: [], warnings: [] };
  const byId = new Map(plan.map((row) => [row.id, row]));
  let unsupported = 0;
  let requests = 0;
  const details: string[] = [];
  const groups = files.map(({ file, data, error }) => {
    const warnings = data?.warnings ?? [];
    draft.warnings.push(...warnings);
    const omissions = Object.entries(data?.unsupported ?? {}).map(([kind, n]) => {
      unsupported += n;
      return `${kind} (${n})`;
    });
    const items: (ApiCollection | ApiEnvironment)[] = data
      ? [...data.collections, ...data.environments]
      : [];
    const rows = items.map((item) => {
      const row = byId.get(item.id);
      if (!row) throw new Error('Incomplete import plan. Preview again.');
      const { action, name, targetId, requestIds } = row;
      if (data?.handoff && action !== 'copy' && action !== 'skip')
        throw new Error('Handoffs can only be copied or skipped.');
      const local: (ApiCollection | ApiEnvironment)[] =
        'requests' in item ? workspace.collections : workspace.environments;
      const target = local.find((old) => old.id === targetId);
      if (action === 'replace' && !target)
        throw new Error('The import destination changed. Preview again.');
      if (action === 'merge') {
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
      return { ...row, item, target };
    });
    details.push(
      [file, error, ...rows.map((r) => `${r.action} ${r.name}`), ...omissions, ...warnings]
        .filter(Boolean)
        .join(', '),
    );
    return { file, rows, warnings, omissions, error, data };
  });
  const failed = files.filter((f) => f.error).length;
  const unchanged = plan.filter(
    (row) => row.additions && !row.additions.requests.length && !row.additions.variables.length,
  ).length;
  const merged = plan.filter((row) => row.action === 'merge').length - unchanged;
  const replaced = plan.filter((row) => row.action === 'replace').length;
  const skipped = plan.filter((row) => row.action === 'skip').length + unchanged;
  const copied = plan.length - replaced - skipped - merged;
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
  ].join(', ');
  // File paths, labels and error details stay in the local review only.
  const entries = groups.map(({ error, rows, omissions }, index) => ({
    entry: index + 1,
    failed: !!error,
    unsupported: omissions,
    items: rows.map(({ item, action, matchKind, additions }) => ({
      action:
        additions && !additions.requests.length && !additions.variables.length ? 'skip' : action,
      matchKind,
      kind: 'requests' in item ? 'collection' : 'environment',
      variables: additions?.variables.length ?? item.variables.length,
      requests:
        'requests' in item ? (additions?.requests.length ?? item.requests.length) : undefined,
    })),
  }));
  return { draft, groups, failed, replaced, report: { counts, details, entries } };
}

// Include failures and skipped files even when a destination has no edits to undo.
export function batchReport(items: Migration[]): ImportReport {
  return {
    counts: items
      .map(({ report }, index) =>
        items.length > 1 ? `Destination ${index + 1}: ${report.counts}` : report.counts,
      )
      .join(' · '),
    details: items.flatMap(({ workspace, report }) =>
      report.details.map((line) => `${workspace.name}: ${line}`),
    ),
    entries: items
      .flatMap(({ report }) => report.entries)
      .map((row, index) => ({ ...row, entry: index + 1 })),
  };
}
