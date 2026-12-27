# Project memory

Write down why station IDs keep their leading zeros. The next session can find that decision, even when you switch from Claude Code to Codex.

## Keep a decision

Choose a vault during setup. Mesa stores notes as local Markdown. Open it in Mesa, Obsidian or your editor. Keep the reason beside a decision so an agent can tell when it applies.

`mesa vault save decision --project lantern-cove --title "Station IDs" --decision "Keep leading zeros" --rationale "Shared links use the original ID"`

## Find it in another session

Open **More > Vault**, search for "station" and select the note. Or use `mesa vault context lantern-cove --json` followed by `mesa vault search station --project lantern-cove --json`. Use the returned path with `mesa vault read PATH`.

Import selected material from Jira, Confluence, Notion, ClickUp, Linear or GitHub. Check which project and vault will receive it before importing. When a decision changes, supersede it and use **Tidy up** to review older notes before archiving them.
