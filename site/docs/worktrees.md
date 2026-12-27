# Git worktrees and cleanup

A worktree gives a session its own checkout of a repository. The main folder can stay on your branch while another agent edits its own files.

## Start an isolated change

Choose a worktree for the new session or run `mesa open tide-api --worktree`. Check the path in Mesa and run `mesa worktrees list tide-api` to see which sessions hold each checkout.

## Prepare a checkout

In **Settings > Git & Worktrees**, review the worktree location, carryover settings and scripts. Check **Projects** for overrides. Only approve scripts you have read. If setup failed, fix the cause before [rerunning it](/docs/cli#mesa-worktrees-rerun).

## Clean up safely

Check for uncommitted work and confirm the branch was merged. Pin any worktree you want to keep. The stale list looks for merged, idle checkouts with no pending edits or session. Inspect the [cleanup preview](/docs/cli#mesa-worktrees-preview) before removal, recycling or deleting a branch. Check the Inbox for automatic cleanup activity.
