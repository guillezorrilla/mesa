import { counted } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import { useNoOrigin } from '@/features/prs/setup/useNoOrigin';
import { BranchPicker } from './BranchPicker';
import type { GitColumnState } from './useGitColumn';

/** The checkout's branch, how far it is from the default one, and its pull request or Create PR. */
export function BranchBar(props: {
  project: string;
  branch: GitColumnState['branch'];
  changed: number;
  pr?: number;
  creating: boolean;
  onChecks: (number: number) => void;
  onCreate: () => void;
}) {
  const { project, branch, changed, pr } = props;
  const noOrigin = useNoOrigin(project);
  const { name, base, ahead } = branch;
  return (
    <header className="grid grid-cols-[minmax(0,1fr)] gap-1 px-3 pt-3 pb-2">
      <div className="flex min-w-0 items-center gap-2">
        <BranchPicker branch={branch} />
        <span className="ml-auto shrink-0">
          {pr !== undefined ? (
            <Button
              size="sm"
              variant="outline"
              title="Show its checks and comments"
              onClick={() => props.onChecks(pr)}
            >
              #{pr}
            </Button>
          ) : noOrigin ? (
            <PutOnGitHub project={project} shape="button" />
          ) : (
            name &&
            name !== base && (
              <Button size="sm" disabled={props.creating} onClick={props.onCreate}>
                Create PR
              </Button>
            )
          )}
        </span>
      </div>
      <p className="text-muted-foreground text-xs">
        {base && name !== base && `${ahead} ahead of ${base}, `}
        {counted(changed, 'file')} changed
      </p>
    </header>
  );
}
