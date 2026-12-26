import { useState } from 'react';

/**
 * The project a screen is narrowed to, empty for all: picked there, and set again by each new
 * `opened`, the view that opened the screen.
 */
export function useProjectFilter(opened?: { project?: string }) {
  const [project, setProject] = useState(opened?.project ?? '');
  const [last, setLast] = useState(opened);
  // While rendering, not in an effect: the screen never reads the project it was on before.
  if (opened && opened !== last) {
    setLast(opened);
    setProject(opened.project ?? '');
  }
  return [project, setProject] as const;
}
