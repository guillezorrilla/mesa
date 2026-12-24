import type { GitGraphCommit } from '@mesa/core';
import { Button } from '@/components/ui/button';
import type { CommitMenu } from './actions/CommitMenuItems';
import { COMMIT_ACTIONS } from './actions/commitActions';

/** The head of a commit's changes: its subject, who made it and when, and its actions. */
export function CommitTitle(props: { commit: GitGraphCommit; menu: CommitMenu }) {
  const { commit, menu } = props;
  const { ask } = menu;
  return (
    <>
      <h3 className="text-base font-semibold [overflow-wrap:anywhere]">{commit.subject}</h3>
      <p className="mt-0.5 text-xs text-muted-foreground">
        {commit.author}, {new Date(commit.authoredAt).toLocaleString()},{' '}
        <span className="font-mono">{commit.oid.slice(0, 7)}</span>
      </p>
      <div className="mt-2 flex flex-wrap gap-2">
        {ask &&
          (['cherryPick', 'revert'] as const).map((action) => (
            <Button key={action} size="xs" variant="outline" onClick={() => ask(action, commit)}>
              {COMMIT_ACTIONS[action].name}
            </Button>
          ))}
        <Button size="xs" variant="outline" onClick={() => menu.copy(commit)}>
          Copy hash
        </Button>
      </div>
    </>
  );
}
