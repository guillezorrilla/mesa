import type { ReactNode } from 'react';

/** The frame around rows of finished worktrees. */
export function WorktreeList(props: { children: ReactNode }) {
  return <ul className="overflow-hidden rounded-md border bg-card">{props.children}</ul>;
}
