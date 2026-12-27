# Sessions and workers

Put a worker on the importer and another on regression tests. Each gets a separate checkout. Their coordinator collects the results and brings you the decisions.

## Start a session

Select a project and start a session with a goal. Choose Claude Code, Codex or Antigravity CLI. Select a worktree when another session is changing the same files. Use `mesa open api --with web --worktree` when one change spans two registered projects.

The Session Board shows which work needs you. Open a session to answer a prompt, or open **Office** for a live view of each project. Close the window and sessions keep running in tmux while the machine is awake.

## Coordinate work

Ask the first agent to plan the tasks and their dependencies. From that session, `mesa worker api "Test both station ID formats"` starts a worker in a separate worktree. Workers inherit the parent's agent unless you choose another. A worker reports done, failed or blocked. Open its card in Chat to inspect the work, answer a question or send the next task.

## Hand off a conversation

Run `mesa sessions` to find the session ID. Write what you verified and what remains in handoff.md. Use `mesa handoff ID --agent codex --note handoff.md` to give the next agent the goal and a note. Save lasting decisions in the vault first.
