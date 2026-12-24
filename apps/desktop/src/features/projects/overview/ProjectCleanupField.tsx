import type { ProjectRow } from '@mesa/core';
import { warningOf } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { companyOf } from '@/features/organization/company';
import { CleanupAfterField, cleanupWord } from '@/features/worktrees/cleanup/CleanupAfterField';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

const PATH = 'worktrees.cleanupAfterDays';

/**
 * When Mesa removes this project's finished worktrees by itself: its own setting, saved in its
 * mesa.yaml, else the profile's; only shown when the company decides it.
 */
export function ProjectCleanupField(props: { project: ProjectRow; onChanged: () => void }) {
  const { project } = props;
  const config = useCommand('config.get').data;
  const run = useRun();
  const { acting, act } = useAct();
  if (!config) return null;
  const profile = config.worktrees.cleanupAfterDays;
  const company = companyOf(config);
  if (company?.sets(PATH))
    return (
      <Muted size="xs">
        Clean up finished after: {cleanupWord(profile)}, set by {company.name}
      </Muted>
    );
  return (
    <div className="flex items-center gap-2" title="For this project, saved in its mesa.yaml">
      <Muted size="xs">Clean up finished after</Muted>
      <CleanupAfterField
        project={project.name}
        value={project.overrides.worktrees?.cleanupAfterDays ?? profile}
        disabled={acting}
        onChange={(days) =>
          void act(async () => {
            // The profile's value leaves the override out, so a later profile change applies.
            const value = days === profile ? undefined : days;
            const saved = await run('projects.set', { name: project.name, path: PATH, value });
            if (!saved) return undefined;
            props.onChanged();
            return warningOf(saved);
          })
        }
      />
    </div>
  );
}
