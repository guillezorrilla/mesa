import { ChevronDown, GitBranch } from 'lucide-react';
import { PickMenu } from '@/components/controls/PickMenu';
import type { GitColumnState } from './useGitColumn';

/** The checkout's branch as a menu of the local ones: one picked is checked out, one typed is made. */
export function BranchPicker({ branch }: { branch: GitColumnState['branch'] }) {
  const { name, acting, branches } = branch;
  const local = branches.data?.branches ?? [];
  return (
    <PickMenu
      label="Branches"
      search="Search branches, or name a new one"
      empty="No branch matches."
      typed={(words) => `Make branch ${words}`}
      items={local.map((each) => ({ value: each.name, name: each.name }))}
      picked={name ? [name] : []}
      onPick={(picked) => {
        if (picked === name) return;
        if (local.some((each) => each.name === picked)) void branch.change('checkout', picked);
        else void branch.start(picked);
      }}
      trigger={
        <button
          type="button"
          aria-label={`Branch ${name ?? 'Detached HEAD'}`}
          title={name}
          disabled={acting}
          className="flex min-h-8 min-w-0 items-center gap-1.5 rounded-md font-mono text-xs outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50"
        >
          <GitBranch aria-hidden className="size-4 shrink-0 text-state-working" />
          <span className="truncate">{name ?? 'Detached HEAD'}</span>
          <ChevronDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        </button>
      }
    />
  );
}
