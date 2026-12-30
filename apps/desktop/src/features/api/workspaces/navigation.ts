import type { ApiLibrary, ApiWorkspace } from '@mesa/core/browser';
import { validView } from '../import/migration';

/** Where each workspace was left. Only IDs, so no name, URL or value is kept outside the library. */
export type Navigation = { active?: string; views?: Record<string, ApiWorkspace['view']> };

export function navigationOf({ activeWorkspace, workspaces }: ApiLibrary): Navigation {
  return {
    active: activeWorkspace,
    views: Object.fromEntries(workspaces.map((w) => [w.id, w.view])),
  };
}

/** `library` opened where it was left, or at its saved view once what was open is gone. */
export function resume(library: ApiLibrary, { active, views }: Navigation): ApiLibrary {
  const open = library.workspaces.some((w) => w.id === active && !w.archived);
  return {
    ...library,
    activeWorkspace: open ? active : library.activeWorkspace,
    workspaces: library.workspaces.map((w) => {
      const left = views?.[w.id];
      const view = validView(w, left);
      return view && view.current === left?.current ? { ...w, view } : w;
    }),
  };
}
