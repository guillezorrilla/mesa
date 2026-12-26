import type { SkillInventoryRow } from '@mesa/core';
import { GUIDELINES } from '@mesa/core/browser';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/**
 * Which skills are on, in the profile and in `project`, and turning one on or off in either: each
 * change is synced to the agents, and then `refresh` lists the skills again.
 */
export function useSkillPolicy(project: string, refresh: () => Promise<unknown>) {
  const config = useCommand('config.get');
  const projects = useCommand('projects.list');
  const run = useRun();
  const { acting, act } = useAct();
  const toggle = (row: SkillInventoryRow) =>
    act(async () => {
      const enabled = config.data?.skills ?? [];
      const next = enabled.includes(row.name)
        ? enabled.filter((name) => name !== row.name)
        : [...enabled, row.name];
      const changed = await run('config.set', { path: 'skills', value: next });
      if (!changed) return undefined;
      const synced = await run('skills.sync', { project });
      await Promise.all([config.refresh(), refresh()]);
      if (!synced) return undefined;
      return warningOf(synced);
    });
  const toggleProject = (row: SkillInventoryRow, enabled: boolean) =>
    act(async () => {
      const changed = await run('skills.set', { project, name: row.name, enabled });
      if (!changed) return undefined;
      const synced = await run('skills.sync', { project });
      await Promise.all([projects.refresh(), refresh()]);
      if (!synced) return undefined;
      return warningOf(synced);
    });
  return {
    acting,
    /** Whether the profile's list, and the project's, were read. */
    read: { profile: Boolean(config.data), project: Boolean(projects.data) },
    /** Where `name` is on; `setting` when sessions.guidelines turns it on, which Settings owns. */
    on: (name: string) => ({
      profile: config.data?.skills.includes(name),
      project: projects.data?.find((row) => row.name === project)?.skills.includes(name),
      setting: name === GUIDELINES && config.data?.sessions.guidelines,
    }),
    toggle,
    toggleProject,
    sync: () =>
      act(async () => {
        const synced = await run('skills.sync', { project });
        if (!synced) return undefined;
        await refresh();
        return warningOf(synced);
      }),
  };
}

export type SkillPolicy = ReturnType<typeof useSkillPolicy>;
