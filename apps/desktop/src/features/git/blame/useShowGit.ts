import { useNavigate } from '@/lib/window/useNavigate';
import type { GitPlace } from '@/lib/window/workspaceView';

/** Shows a file's history or a commit in the project's Git tab; none where the app cannot go there. */
export function useShowGit(project: string) {
  const navigate = useNavigate();
  return (
    navigate && ((git: GitPlace) => navigate({ kind: 'project', name: project, tab: 'git', git }))
  );
}
