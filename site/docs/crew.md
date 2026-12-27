# Workers, tasks and gates

Use a coordinator session for work that splits into independent parts. For a regression, one worker can reproduce the failure while another reads the importer.

## Delegate a task

Start from the coordinating session. Give each worker an explicit scope, expected result and check to run. Ask one to investigate without editing if both would touch the same file. Monitor the Crew pane with Cmd+Shift+C and inspect the [session tree](/docs/cli#mesa-sessions).

## Track dependencies

Record tasks in a task graph and list what must finish first. Run `mesa tasks --ready` for work that can start. Open `mesa tasks show ID` to inspect a blocked task. Read the worker's report before retrying a failure.

## Resolve a decision gate

If the public ID must change, stop that task for a decision. Check `mesa gates`, compare the options and record your choice. See [decision gates](/docs/cli#gates). Verify the combined diff and run the project checks before merging worker branches.
