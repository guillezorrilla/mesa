import type {
  ApiCollection,
  ApiEnvironment,
  ApiImport,
  ApiImportMember,
  ApiPlanInput,
  ApiPlanRow,
  ApiWorkspace,
} from '@mesa/core/browser';

export type Preview = ApiImportMember;
export type Choices = Pick<ApiPlanInput, 'all' | 'choices'>;
export type ImportReport = ReturnType<typeof review>['report'];
export type Migration = { workspace: ApiWorkspace; draft: ApiImport; report: ImportReport };

export const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;

function inventory({
  collections,
  environments,
}: Pick<ApiWorkspace, 'collections' | 'environments'>) {
  return {
    collections: collections.map(({ id, postmanId, name, requests }) => ({
      id,
      postmanId,
      name,
      requests: requests.map(({ id, postmanId }) => ({ id, postmanId })),
    })),
    environments: environments.map(({ id, postmanId, name }) => ({ id, postmanId, name })),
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

export function review(files: Preview[], workspace: ApiWorkspace, plan: ApiPlanRow[]) {
  const draft: ApiImport = { collections: [], environments: [], warnings: [] };
  const byId = new Map(plan.map((row) => [row.id, row]));
  let unsupported = 0;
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
      const local: (ApiCollection | ApiEnvironment)[] =
        'requests' in item ? workspace.collections : workspace.environments;
      const target = local.find((old) => old.id === targetId);
      if (action === 'replace' && !target)
        throw new Error('The import destination changed. Preview again.');
      if (action !== 'skip') {
        const id = action === 'replace' && target ? target.id : item.id;
        if ('requests' in item) {
          const requests =
            action === 'replace'
              ? item.requests.map((r) =>
                  Object.hasOwn(requestIds, r.id) ? { ...r, id: requestIds[r.id] ?? r.id } : r,
                )
              : item.requests;
          draft.collections.push({ ...item, id, name, requests });
        } else draft.environments.push({ ...item, id, name });
      }
      return { ...row, item, target };
    });
    details.push(
      [file, error, ...rows.map((r) => `${r.action} ${r.name}`), ...omissions, ...warnings]
        .filter(Boolean)
        .join(', '),
    );
    return { file, rows, warnings, omissions, error };
  });
  const failed = files.filter((f) => f.error).length;
  const requests = draft.collections.reduce((sum, c) => sum + c.requests.length, 0);
  const replaced = plan.filter((row) => row.action === 'replace').length;
  const skipped = plan.filter((row) => row.action === 'skip').length;
  const copied = plan.length - replaced - skipped;
  const counts = [
    count(draft.collections.length, 'collection'),
    count(requests, 'request'),
    count(draft.environments.length, 'environment'),
    `${copied} copied`,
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
    items: rows.map(({ item, action, matchKind }) => ({
      action,
      matchKind,
      kind: 'requests' in item ? 'collection' : 'environment',
      variables: item.variables.length,
      requests: 'requests' in item ? item.requests.length : undefined,
    })),
  }));
  return { draft, groups, failed, replaced, report: { counts, details, entries } };
}
