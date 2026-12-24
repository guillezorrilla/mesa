import type { ProjectRow, TreeRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useCallback, useRef, useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/**
 * Where a new session runs: the project's main checkout, a new worktree, a plain terminal, or
 * `own`, a new worktree where the project can have one and its folder where it cannot.
 */
export type SessionLocation = 'main' | 'worktree' | 'terminal' | 'own';

/** What a child start says: a child's news comes back to its parent (CONTEXT.md, Child report). */
export const CHILD_START_HINT = 'Its news comes back to this session as child reports';

/** What a new session starts from: by default the project in view, on its main checkout. */
export type SessionPreset = {
  project?: string;
  general?: boolean;
  location?: SessionLocation;
  parent?: string;
  /** An existing linked worktree to run in. */
  checkout?: string;
};

/**
 * `requestNewSession` starts a session at once: no dialog, and no agent, so
 * `mesa open` takes the project's, else the profile default. With no project named, the one in
 * view, else the first that exists. Once it opens, it is shown through `navigateLatest`.
 * `starting` lists the sessions starting, by project (GENERAL_PROJECT for General): the sidebar
 * shows each until it opens. The same start pressed again while it opens (a double click, a slow
 * machine) is dropped, so it is one session; a different start runs beside it.
 */
export function useStartSession(props: {
  view: WorkspaceView;
  sessions: readonly TreeRow[];
  projects: readonly ProjectRow[] | undefined;
  navigate: (view: WorkspaceView) => void;
  /** The latest navigate: files may have been edited while a session opened. */
  navigateLatest: (view: WorkspaceView) => void;
}) {
  const { view, sessions, projects, navigate, navigateLatest } = props;
  const call = useCall();
  const toast = useToast();
  const [starting, setStarting] = useState<string[]>([]);
  const inFlight = useRef(new Set<string>());
  const requestNewSession = useCallback(
    async (preset: SessionPreset = {}) => {
      const inView =
        view.kind === 'project'
          ? view.name
          : view.kind === 'session'
            ? sessions.find((session) => session.id === view.id)?.project
            : undefined;
      const project = preset.general
        ? undefined
        : (preset.project ??
          (inView && inView !== GENERAL_PROJECT ? inView : undefined) ??
          projects?.find((entry) => entry.exists)?.name);
      if (!preset.general && !project) {
        navigate({ kind: 'sessions' });
        return;
      }
      const key = project ?? GENERAL_PROJECT;
      const request = JSON.stringify([key, preset.location, preset.parent, preset.checkout]);
      if (inFlight.current.has(request)) return;
      inFlight.current.add(request);
      setStarting((current) => [...current, key]);
      try {
        const open = (location = preset.location) =>
          call('sessions.open', {
            ...(project ? { project } : { general: true }),
            parent: preset.parent,
            terminal: location === 'terminal' || undefined,
            worktree: location === 'worktree' || location === 'own' || undefined,
            checkout: preset.checkout,
          });
        let result = await open();
        if (!result.ok && result.error.code === 'usage' && preset.location === 'own' && project) {
          // Refused as the project is no Git repository, or for another reason, which is said.
          const git = await call('git.status', { project });
          if (!git.ok && git.error.code === 'usage') result = await open('main');
        }
        if (!result.ok) {
          toast(result.error.message);
          return;
        }
        const opened = result.data;
        // No confirmation, as the session shows; a warning (hooks to trust) still says so.
        const warning = warningOf(opened);
        if (warning) toast(warning.text, warning.tone);
        navigateLatest({ kind: 'session', id: opened.id });
      } finally {
        inFlight.current.delete(request);
        setStarting((current) => current.filter((_, i) => i !== current.indexOf(key)));
      }
    },
    [view, sessions, projects, call, navigate, navigateLatest, toast],
  );
  return { starting, requestNewSession };
}
