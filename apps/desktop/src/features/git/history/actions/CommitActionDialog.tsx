import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { COMMIT_ACTIONS } from './commitActions';
import type { CommitActions } from './useCommitActions';

/** Asks once before an action on a commit, saying what it will do. */
export function CommitActionDialog(props: {
  asked: NonNullable<CommitActions['asked']>;
  actions: CommitActions;
  branch: string | null;
}) {
  const { asked, actions } = props;
  const { action, commit } = asked;
  const { name, will } = COMMIT_ACTIONS[action];
  const [branch, setBranch] = useState('');
  return (
    <ActionDialog
      testId="git-commit-action-dialog"
      title={`${name}${action === 'branch' ? '' : ` ${commit.oid.slice(0, 7)}`}?`}
      description={will(commit, props.branch)}
      submit={{
        label: action === 'branch' ? 'Create branch' : name,
        testId: 'confirm-git-commit-action',
        disabled: actions.acting || (action === 'branch' && !branch.trim()),
      }}
      onSubmit={() => actions.start(branch.trim())}
      onCancel={actions.cancel}
    >
      <p className="text-sm">
        {commit.subject}{' '}
        <span className="font-mono text-xs text-muted-foreground">{commit.oid.slice(0, 7)}</span>
      </p>
      {action === 'branch' && (
        <Input
          autoFocus
          aria-label="New branch name"
          placeholder="Branch name"
          value={branch}
          onChange={(event) => setBranch(event.target.value)}
        />
      )}
    </ActionDialog>
  );
}
