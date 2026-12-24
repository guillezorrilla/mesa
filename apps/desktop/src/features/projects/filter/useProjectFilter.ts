import { useEffect, useState } from 'react';

/**
 * The project a screen is narrowed to, empty for all: picked there, and set again by each new
 * `opened`, the view that opened the screen.
 */
export function useProjectFilter(opened?: { project?: string }) {
  const [project, setProject] = useState(opened?.project ?? '');
  useEffect(() => {
    if (opened) setProject(opened.project ?? '');
  }, [opened]);
  return [project, setProject] as const;
}
