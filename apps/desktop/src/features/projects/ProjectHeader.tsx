import type { ProjectRow } from '@mesa/core';
import { actionable } from '@mesa/core/browser';
import { Folder, Library, MoreHorizontal } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { CountPill } from '@/components/figures/CountPill';
import { Button } from '@/components/ui/button';
import { useSharedPrs } from '@/features/prs/usePrs';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import type { useAct } from '@/lib/calls/useAct';
import { useNavigate } from '@/lib/window/useNavigate';
import { ProjectActionsMenu } from './actions/ProjectActionsMenu';

/**
 * The project page's name, the way to its reviews, with how many ask something of the person, and
 * to its part of the vault, and its actions menu.
 */
export function ProjectHeader(props: {
  project: ProjectRow;
  acting: boolean;
  act: ReturnType<typeof useAct>['act'];
  onChanged: () => void;
  onUnregistered: () => void;
}) {
  const { project } = props;
  const navigate = useNavigate();
  // The count comes from the app's one read of every project.
  const reviews =
    useSharedPrs()?.list.data?.prs.filter(
      (pr) => pr.project === project.name && actionable(pr.bucket),
    ).length ?? 0;
  const Reviews = COMMAND_ICONS.reviews;
  return (
    <div className="flex items-center gap-2">
      <Folder aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">
        <h2 className="truncate font-semibold text-lg tracking-tight">{project.label}</h2>
        <p className="sr-only">
          {project.name} · {project.path}
        </p>
      </div>
      {navigate && (
        <>
          <Button
            size="sm"
            variant="ghost"
            data-testid="project-reviews-link"
            onClick={() => navigate({ kind: 'reviews', project: project.name })}
          >
            <Reviews aria-hidden /> Reviews
            {reviews > 0 && <CountPill count={reviews} className="tabular-nums" />}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            data-testid="project-vault-link"
            onClick={() => navigate({ kind: 'vault', project: project.name })}
          >
            <Library aria-hidden /> Vault
          </Button>
        </>
      )}
      <ProjectActionsMenu {...props}>
        <IconButton label="Project actions" icon={MoreHorizontal} data-testid="project-menu" />
      </ProjectActionsMenu>
    </div>
  );
}
