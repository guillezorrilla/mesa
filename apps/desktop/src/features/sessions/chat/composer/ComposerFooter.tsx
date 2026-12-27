import { Folder, GitBranch, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';

export function ComposerFooter({
  workspace,
  children,
}: {
  workspace?: { project: string; branch?: string; open: (panel: 'files' | 'git') => void };
  children?: ReactNode;
}) {
  if (!workspace && !children) return null;
  return (
    <div className="flex min-w-0 flex-wrap items-center justify-end gap-x-1 px-1 text-muted-foreground">
      {workspace && (
        <div className="mr-auto flex min-w-0 max-w-full items-center gap-1">
          <WorkspaceLink
            icon={Folder}
            label="Open Files"
            text={workspace.project}
            onClick={() => workspace.open('files')}
          />
          {workspace.branch && (
            <>
              <span className="h-4 border-l" />
              <WorkspaceLink
                icon={GitBranch}
                label="Open Git"
                text={workspace.branch}
                onClick={() => workspace.open('git')}
              />
            </>
          )}
        </div>
      )}
      {children}
    </div>
  );
}

function WorkspaceLink({
  icon: Icon,
  label,
  text,
  onClick,
}: {
  icon: LucideIcon;
  label: string;
  text: string;
  onClick: () => void;
}) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="xs"
      className="min-w-0 shrink font-normal"
      title={label}
      onClick={onClick}
    >
      <Icon aria-hidden />
      <span className="truncate">{text}</span>
    </Button>
  );
}
