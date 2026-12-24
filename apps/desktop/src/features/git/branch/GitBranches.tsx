import { ChevronDown, ChevronRight, GitBranch } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useCommand } from '@/lib/calls/useCommand';
import { useBranches } from './useBranches';

/** The Git footer: a folded count of local branches that opens onto their guarded actions. */
export function GitBranches(props: { project: string; checkout?: string; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const [base, setBase] = useState('');
  // The branch whose delete asks to be confirmed.
  const [deleteName, setDeleteName] = useState<string>();
  const target = { project: props.project, checkout: props.checkout };
  const branches = useCommand('git.branches', target);
  const { acting, create, change } = useBranches(target, branches, props.onChanged);
  const stopDelete = () => setDeleteName(undefined);
  return (
    <section aria-label="Local branches" className="shrink-0 border-t bg-card">
      <button
        type="button"
        aria-expanded={open}
        className="flex w-full items-center gap-2 px-4 py-2.5 text-sm font-medium text-muted-foreground hover:bg-accent/50 hover:text-foreground"
        onClick={() => setOpen((last) => !last)}
      >
        {open ? (
          <ChevronDown aria-hidden className="size-4" />
        ) : (
          <ChevronRight aria-hidden className="size-4" />
        )}
        <GitBranch aria-hidden className="size-4 text-state-working" />
        Branches
        {branches.data && (
          <span className="font-normal text-muted-foreground">
            ({branches.data.branches.length})
          </span>
        )}
      </button>
      {open && (
        <div className="max-h-64 space-y-3 overflow-y-auto px-4 pb-3">
          <form
            className="flex flex-wrap gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              void create(name, base, () => {
                setName('');
                setBase('');
              });
            }}
          >
            <Input
              aria-label="New branch name"
              className="min-w-40 flex-1"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="New branch"
            />
            <Input
              aria-label="Start branch from"
              className="min-w-32 flex-1"
              value={base}
              onChange={(event) => setBase(event.target.value)}
              placeholder="Start from HEAD"
            />
            <Button type="submit" disabled={acting || !name.trim()}>
              Create branch
            </Button>
          </form>
          {branches.data?.branches.length === 0 && <Muted>No local branches.</Muted>}
          <ul className="divide-y">
            {branches.data?.branches.map((branch) => (
              <li key={branch.name} className="flex flex-wrap items-center gap-2 py-2 text-sm">
                <span className="min-w-0 flex-1 break-all font-mono">
                  {branch.current ? '* ' : ''}
                  {branch.name}
                </span>
                {branch.checkedOutAt && (
                  <span
                    className="truncate text-xs text-muted-foreground"
                    title={branch.checkedOutAt}
                  >
                    {branch.checkedOutAt}
                  </span>
                )}
                {!branch.current && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={acting || Boolean(branch.checkedOutAt)}
                    onClick={() => void change('checkout', branch.name, stopDelete)}
                  >
                    Checkout
                  </Button>
                )}
                {!branch.checkedOutAt && (
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={acting}
                    onClick={() => setDeleteName(branch.name)}
                  >
                    Delete
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {deleteName && (
            <ActionDialog
              testId="git-delete-branch-dialog"
              title={`Delete branch ${deleteName}?`}
              description="Git will refuse an unmerged branch or one checked out in a worktree."
              submit={{
                label: 'Delete branch',
                testId: 'confirm-git-delete-branch',
                disabled: acting,
                variant: 'destructive',
              }}
              onSubmit={() => void change('delete', deleteName, stopDelete)}
              onCancel={stopDelete}
            >
              <p className="font-mono text-sm">{deleteName}</p>
            </ActionDialog>
          )}
        </div>
      )}
    </section>
  );
}
