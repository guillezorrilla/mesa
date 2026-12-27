# Coding agents and sign-in

Mesa uses Claude Code, Codex and Antigravity CLI. Set up each agent on the machine where its sessions run.

## Check your sign-in

1. Run `mesa doctor` and `mesa agents`. Look for missing executables and account problems.
2. Sign in using your provider's own flow. In **Settings > Coding Agents**, check the agent's configuration and the settings for headless runs.
3. Open a project and ask for a read-only task. Confirm the reply names the files you expected.

## Choose a model and permissions

In Chat, open the agent controls to see the choices that agent supports. Check the model, effort and permission mode. Codex picks up model and approval changes on the next turn. See [session controls](/docs/cli#mesa-sessions-controls) to inspect confirmed values.

## Check hooks

Run `mesa hooks status`. Hooks carry events and queued follow-ups into supported sessions. Inspect [what installation changes](/docs/cli#mesa-hooks-install) before enabling them. Check [Doctor](/docs/troubleshooting) if the app misses a prompt.

## Switch agents

Use [handoff](/docs/sessions#hand-off-a-conversation) for a new conversation with a written summary. Check [swap](/docs/cli#mesa-swap) for switching a live session. Each provider has its own history, permissions and limits.
