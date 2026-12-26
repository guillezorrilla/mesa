import type { ProjectRow, TreeRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useEffect, useRef } from 'react';

/**
 * Reads the projects again when a session runs in one the app does not list: it was registered
 * outside the app (`mesa register`), and its session would show under Other. Once for each name, as
 * a session can outlive its project.
 */
export function useNewProjects(
  projects: readonly ProjectRow[] | undefined,
  sessions: readonly TreeRow[],
  refresh: () => Promise<void>,
) {
  const asked = useRef(new Set<string>());
  useEffect(() => {
    if (!projects) return;
    const known = new Set([GENERAL_PROJECT, ...projects.map((project) => project.name)]);
    const unknown = sessions.flatMap(({ project }) =>
      project && !known.has(project) && !asked.current.has(project) ? [project] : [],
    );
    if (!unknown.length) return;
    for (const name of unknown) asked.current.add(name);
    void refresh();
  }, [projects, sessions, refresh]);
}
