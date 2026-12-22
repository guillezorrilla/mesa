---
type: added
---

Read only, a new permission mode for bots: the bot reads your projects and answers, in Slack too, without ever stopping for your permission, and anything that would change something is refused. Pick it in Edit bot, or with `mesa bots set <name> permissionMode read --widen` and then `mesa bots fresh <name>`.
