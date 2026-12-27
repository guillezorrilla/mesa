# Session Board and Office

Press Cmd+1 to return to Sessions. Start with the session waiting for your input, even if another one produced output more recently.

## Find what needs you

Use Cmd+Shift+K to switch sessions. Open one, check the last turn and answer the pending question. Press Cmd+Shift+U to mark it unread if you need to return later. In the terminal, `mesa sessions --tree` shows the same work with its children.

## See every project in Office

Open **Office** from the title bar. Each project has a room. Point at a desk to see what the agent is doing. Select it to open that session. Bot avatars help you recognize their desks across projects.

## Watch terminals together

Use the grid to keep related terminals visible side by side. Save a named set with [grid save](/docs/cli#mesa-grid-save). Removing that group keeps the underlying sessions.

## Recover a conversation

Check the selected machine and profile, then `mesa sessions --archived`. Use [unarchive](/docs/cli#unarchive) to restore a hidden session, [resume](/docs/cli#resume) for a stopped one or [discover](/docs/cli#discover) for conversations created outside Mesa. Check the project and branch before continuing.
