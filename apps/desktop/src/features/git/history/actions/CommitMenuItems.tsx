import type { GitGraphCommit } from '@mesa/core';
import {
  Copy,
  GitBranchPlus,
  GitCommitHorizontal,
  type LucideIcon,
  Redo2,
  Undo2,
} from 'lucide-react';
import type { ComponentType, ReactNode } from 'react';
import { COMMIT_ACTIONS, type CommitAction } from './commitActions';

const ICONS: Record<CommitAction, LucideIcon> = {
  checkout: GitCommitHorizontal,
  cherryPick: Redo2,
  revert: Undo2,
  branch: GitBranchPlus,
};
const ORDER = ['checkout', 'cherryPick', 'revert', 'branch'] as const;

/** What can be done with a commit; no `ask`: a checkout that takes no action, only its hash. */
export type CommitMenu = {
  ask?: ((action: CommitAction, commit: GitGraphCommit) => void) | undefined;
  copy: (commit: GitGraphCommit) => void;
};

/** A commit's actions as the items (`Item`) of a dropdown or of a right-click menu. */
export function CommitMenuItems(props: {
  commit: GitGraphCommit;
  menu: CommitMenu;
  Item: ComponentType<{ onSelect: () => void; children: ReactNode }>;
}) {
  const { commit, menu, Item } = props;
  const { ask } = menu;
  return (
    <>
      {ask &&
        ORDER.map((action) => {
          const Icon = ICONS[action];
          return (
            <Item key={action} onSelect={() => ask(action, commit)}>
              <Icon aria-hidden /> {COMMIT_ACTIONS[action].name}
            </Item>
          );
        })}
      <Item onSelect={() => menu.copy(commit)}>
        <Copy aria-hidden /> Copy hash
      </Item>
    </>
  );
}
