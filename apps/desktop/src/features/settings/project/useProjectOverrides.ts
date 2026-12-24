import { useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { PendingScripts } from './ApproveScriptsDialog';

/** The project whose overrides show, what saves one, and the approval of its scripts. */
export function useProjectOverrides(props: { project?: string; onChanged: () => void }) {
  const projects = useCommand('projects.list');
  const run = useRun();
  const { acting, act } = useAct();
  const [chosen, setChosen] = useState(props.project);
  const project =
    projects.data?.find((row) => row.name === chosen && row.exists) ??
    projects.data?.find((row) => row.exists);
  const save = (path: string, value: unknown) =>
    void act(async () => {
      if (!project) return undefined;
      const saved = await run('projects.set', { name: project.name, path, value });
      if (!saved) return undefined;
      await projects.refresh();
      props.onChanged();
      // A setup written as one command string (#1033) stays until dismissed.
      return warningOf(saved);
    });
  const pending = Object.entries(project?.unapproved ?? {}) as PendingScripts;
  // The scripts the dialog shows, frozen when it opens: their fingerprints are what trust approves,
  // so a mesa.yaml that changes meanwhile is refused rather than approved unseen.
  const [reviewing, setReviewing] = useState<PendingScripts>();
  const approve = () =>
    void act(async () => {
      if (!project || !reviewing) return undefined;
      const expect = reviewing.map(([, script]) => script.fingerprint);
      // A refusal (the file changed) toasts; either way the list shows what waits now.
      await run('projects.trust', { name: project.name, expect });
      setReviewing(undefined);
      await projects.refresh();
      return undefined;
    });
  return {
    projects: projects.data,
    /** The one chosen, else the first whose folder exists. */
    project,
    choose: setChosen,
    acting,
    save,
    /** The scripts this profile has not approved. */
    pending,
    reviewing,
    review: () => setReviewing(pending),
    cancelReview: () => setReviewing(undefined),
    approve,
  };
}
