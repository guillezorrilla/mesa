# Queue, switch and resume

Choose whether the next step needs the same conversation, a separate branch or a fresh agent.

## Queue a session

Use `mesa open tide-api --after SESSION_ID` for work that must wait until another session ends. Inspect the dependency with `mesa sessions`. A queued message goes to a running conversation instead. See [queued messages](/docs/chat#check-queued-messages).

## Fork or hand off

[Fork](/docs/cli#fork) a supported conversation to try another approach. Use a worktree if both conversations edit files. To transfer the work, write down what you verified and [hand it off](/docs/sessions#hand-off-a-conversation). A swap changes the agent in place for a fresh session. With an existing conversation, Mesa uses a handoff.

## Distinguish sleep from archive

Sleep frees the agent process and keeps the session and worktree. Set the idle interval under **Settings > Sessions**. Use `mesa wake SESSION_ID` to return. Check Archived for sessions you deliberately put away. Review the list before a bulk action, especially when it includes descendants.

## Adopt outside work

Find a Claude Code or interactive Codex conversation started outside Mesa with `mesa discover`. Confirm the project and conversation before choosing **Adopt**. Inspect [adoption options](/docs/cli#adopt) if you want to register it without resuming immediately.
