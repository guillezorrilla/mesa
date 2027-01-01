# Tasks and tickets

See Jira, Linear, ClickUp and GitHub Issues together. Open a ticket and choose whether to investigate it or start the implementation.

## Follow a backlog

Connect a tracker in **Settings > Connections**. Open **Tasks**, pick a source, and choose a sprint, cycle, list or repository. Use **Assigned to me** to narrow the list.

Switch to **Board** to see the columns your team set up in Jira, Linear or ClickUp, or Open and Closed for GitHub. Cards show their epic, project or milestone. Group by one of them to add a row for each and keep the columns. Drag a card to another column to change its status in the tracker. If you connected Jira before Mesa 1.9.1, connect it again to see its columns.

## Start from a ticket

Select a ticket to read the conversation and activity. Choose **Start session** and the project. **Investigate** asks for a cause and evidence without changing code. **Start goal** asks the agent to implement and check the change, commit on a branch and push it. Check the project and permissions before starting.

For a registered project with a connected tracker, the command is `mesa open my-app --from ENG-123 --as goal`. Open the linked session from the ticket to follow progress.
