# ADR-0045: An Antigravity session's Chat runs through its ACP server

Status: accepted
Date: 2026-12-22

## Context

Structured view (ADR-0029) needs an agent that speaks a protocol rather than a screen. Claude Code has stream-json and Codex its app-server; Antigravity CLI had nothing when Mesa took it in (1.2.12), so it had only a Terminal, a state guessed from its screen, and no place as a Worker or a Bot. Antigravity CLI 1.6.2 has `agy acp`, a server of the Agent Client Protocol on stdin and stdout, an `auto` mode that reviews its own steps, hooks for a turn's end and its tools, and a full transcript on disk. The owner asked for it wherever Claude Code and Codex are, when it is installed (2026-12-22).

ADR-0029 weighed ACP as an adapter in front of every agent and left it, to look at again "if an agent ships one". One has.

## Decision

- `mesa host` runs `agy acp` behind the same runner seam as the others. One module, `agents/antigravity/acp.rs`, turns its messages into the lines Claude Code's stream-json would have, and Mesa's actions into its requests. The journal, the chat, the permission cards, the phone and `mesa logs` read one format and do not know the difference.
- It is for Antigravity only. Claude Code and Codex keep their own protocols, which say more (suggested rules, steering a turn, usage).
- The model, the thinking level (Mesa's effort) and the mode are ACP session settings, set after the session opens and before its first message, as `agy acp` takes no flags for them. A resume sets them again, as it forgets them.
- Its transcripts are read as Claude Code's by one module too, `agents/antigravity/lines.rs`, so chat history, context use, vault capture and replies come from the readers there are.
- State comes from its hooks: `PreInvocation`, `PostToolUse` and `Stop`, in the one entry `mesa hooks install` writes. What no hook says, a permission asked for and a turn that ends without `Stop`, the host logs in Structured view and the screen tells in Terminal view.
- A bot's modes map to its own: `ask` to `default`, `edits` to `accept-edits`, `trust` to `auto`. It has none for `read`, which refuses rather than asks, so the host holds it to that (ADR-0039, 2027-01-01). In a Terminal, asking each time is given by `--settings` for that launch only, since `--mode` has no word for it and nothing may change the person's own settings.
- Its `auto` review asks about Mesa's own commands too, and it takes no allow rule for one launch. In Structured view the host answers for the commands Claude Code and Codex already run unasked (ADR-0031), when the request is one such command, in the session's own folder, and nothing else: no chain, redirect, substitution or variable. In Terminal view the person answers.
- A mode set in the Chat, and the one a Chat is in when it goes to Terminal, is kept on the record as `agentMode`, and the session, or the successor it hands off to, starts in it again (one started in plan starts in plan, as Claude Code's does): a Chat asks by default and Antigravity's own terminal does not, so leaving it unsaid would let the agent do more than the person saw. A bot's new mode replaces it. Since 2026-12-23 Claude Code's is kept the same way: its terminal may start in `auto` by itself while its Chat starts asking. Its mode in a terminal is the one its screen names, or its hooks named last once it is gone; a screen that names none counts as asking; and a bot's or a share's mode, or skipPermissions, holds over it.
- What the company manages (`agents.antigravity.mode` and `sandbox`, ADR-0043) holds over a bot's mode, a shared one's and one set in the Chat, as Codex's does.
- A command that asks to leave the sandbox says so on its permission card.
- A denial ends its turn, so a typed reason goes to it as its next message.
- It is offered where it is installed: `mesa agents models` has an `antigravity` list only then, and the app's pickers follow that list.

## Consequences

- An Antigravity session can be a Worker, a Bot, asleep and woken, captured to the vault, and switched between Chat and Terminal with its conversation kept.
- An older `agy` has no `acp`, `auto` or `Stop`: its Chat says it needs 1.6 or later, a bot's mode is refused with the version it needs, and Doctor names the version this was checked on.
- The hook entry grew from one event to three, so an older install reads as stale until Update hooks.
- Its native history, search, adoption and fork are still out: `agy` has no list of conversations or fork that Mesa has qualified. A permission prompt in its Terminal is answered there.
- A plan check by an advisor asks Antigravity for its plan and cannot hold it, as with Codex.
- ACP has no word for steering, so a message sent mid-turn waits for the turn's end.

## Evidence

[docs/spikes/antigravity-acp.md](../spikes/antigravity-acp.md), Antigravity CLI 1.6.2 on 2026-12-22.

## Addendum, 2026-12-24 (#1635)

Antigravity CLI 1.6.4 changes some of the above; the evidence is in the spike.

- Fork is in, in Structured view only: the host opens the copy with ACP's `session/fork`. In Terminal view it is refused, as the command line has none. Its history, search and adoption are still out.
- A fork of a Structured session is Structured, for each agent. The record keeps the conversation it copies as `forkOf`, and its host starts the copy: Claude Code with `--resume --fork-session`, Codex with `thread/fork`. Once the copy has a conversation of its own, that one is resumed.
- Mesa declares ACP's form elicitation, so the agent's questions are cards. A form with several is one card after another, and goes back when all are answered; one a card cannot show is declined.
- "Allow always" is offered only when a permission request has that option. No request seen in 1.6.4 did.
- A message sent mid-turn still waits for the turn's end.
