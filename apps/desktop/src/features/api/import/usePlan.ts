import type { ApiImportAction, ApiReconciled, ApiWorkspace } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Preview } from './inventory';
import { type Choices, planInput, review } from './review';

type Plan = {
  workspace: ApiWorkspace;
  files: Preview[];
  choices: Choices;
  /** Handoff changes to take, by incoming collection. */
  accepted: Record<string, string[]>;
  pending: boolean;
  summary?: ReturnType<typeof review>;
  error?: string;
};

export function usePlan(
  workspace: ApiWorkspace,
  preview: Preview[] | undefined,
  workspaces: ApiWorkspace[],
) {
  const call = useCall();
  const [routes, setRoutes] = useState<Record<number, string>>({});
  const [plans, setPlans] = useState<Plan[]>([]);
  const available = new Map(workspaces.filter((w) => !w.archived).map((w) => [w.id, w]));
  const destination = (index: number) => available.get(routes[index] ?? workspace.id) ?? workspace;

  // A changed file set invalidates that destination's matches and replacement choices.
  // Compare the actual files and workspace, since the list of workspaces can be rebuilt.
  const groups = new Map<ApiWorkspace, Preview[]>();
  preview?.forEach((file, index) => {
    const target = destination(index);
    const group = groups.get(target);
    if (group) group.push(file);
    else groups.set(target, [file]);
  });
  const next = Array.from(groups, ([target, files]) => {
    const prior = plans.find((p) => p.workspace.id === target.id);
    if (
      prior &&
      prior.workspace.collections === target.collections &&
      prior.workspace.environments === target.environments &&
      prior.files.length === files.length &&
      files.every((file, i) => file === prior.files[i])
    )
      return prior.workspace === target ? prior : { ...prior, workspace: target };
    return { workspace: target, files, choices: {}, accepted: {}, pending: true };
  });
  if (next.length !== plans.length || next.some((p, index) => p !== plans[index])) setPlans(next);

  useEffect(() => {
    if (!plans.some((p) => p.pending)) return;
    let current = true;
    async function read() {
      const results: Plan[] = [];
      for (const plan of plans) {
        if (!plan.pending) {
          results.push(plan);
          continue;
        }
        const { files, workspace, choices, accepted } = plan;
        const reply = await call('api.plan', planInput(files, workspace, choices));
        if (!current) return;
        const done = { files, workspace, choices, accepted, pending: false };
        if (!reply.ok) {
          results.push({ ...done, error: reply.error.message || 'Could not plan import.' });
          continue;
        }
        const reconciled = new Map<string, ApiReconciled>();
        let error = '';
        for (const { data, base } of files) {
          if (!data?.handoff) continue;
          for (const incoming of data.collections) {
            const row = reply.data.find((r) => r.id === incoming.id);
            const local = workspace.collections.find((c) => c.id === row?.targetId);
            if (row?.action !== 'merge' || !local) continue;
            const accept = accepted[incoming.id] ?? [];
            const merged = await call('api.reconcileHandoff', { local, incoming, base, accept });
            if (!current) return;
            if (merged.ok) reconciled.set(incoming.id, merged.data);
            else error = merged.error.message || 'Could not compare the handoff.';
          }
        }
        if (error) {
          results.push({ ...done, error });
          continue;
        }
        try {
          results.push({ ...done, summary: review(files, workspace, reply.data, reconciled) });
        } catch {
          results.push({ ...done, error: 'Incomplete import plan. Preview again.' });
        }
      }
      setPlans((latest) => (latest === plans ? results : latest));
    }
    void read();
    return () => {
      current = false;
    };
  }, [call, plans]);

  function change(plan: Plan, patch: Partial<Pick<Plan, 'choices' | 'accepted'>>) {
    setPlans((old) => old.map((p) => (p === plan ? { ...p, ...patch, pending: true } : p)));
  }
  const summaries = plans.flatMap((plan) => {
    if (!plan.summary) return [];
    const { workspace, choices, accepted } = plan;
    return [
      {
        ...plan.summary,
        workspace,
        pick: (ids: string[], action: ApiImportAction) =>
          change(plan, {
            choices: {
              ...choices,
              choices: { ...choices.choices, ...Object.fromEntries(ids.map((id) => [id, action])) },
            },
          }),
        setAll: (all: ApiImportAction) => change(plan, { choices: { all } }),
        accepted,
        accept: (id: string, changes: string[]) =>
          change(plan, { accepted: { ...accepted, [id]: changes } }),
      },
    ];
  });
  return {
    pending: plans.some((p) => p.pending),
    error: plans.find((p) => p.error)?.error,
    summaries: summaries.length && summaries.length === plans.length ? summaries : undefined,
    destinationFor: (index: number) => destination(index).id,
    assign: (indices: number[], id: string) => {
      if (!available.has(id)) return;
      setRoutes((old) => ({ ...old, ...Object.fromEntries(indices.map((i) => [i, id])) }));
    },
    reset: () => {
      setRoutes({});
      setPlans([]);
    },
    retry: () =>
      setPlans((old) => old.map((p) => (p.error ? { ...p, error: undefined, pending: true } : p))),
  };
}
