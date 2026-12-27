# Projects and repositories

A project connects a working folder to its sessions, notes and settings. Start with one repository you trust.

## Register a folder

Open the project picker and add a local folder. For a checkout already on disk, the CLI equivalent is:

    mesa register ~/code/tide-api
    mesa projects

Use the project name returned by the second command in later examples. For a remote repository, see [clone a project](/docs/cli#mesa-projects-clone).

## Check project settings

In **Settings > Projects**, select the project. Review its Files, Terminal, Worktrees and Scripts sections. Inspect any setup, teardown or check commands declared in `mesa.yaml` before trusting them. Recheck when the file changes.

## Start work across repositories

Register both checkouts. Run `mesa open tide-api --with harbour-web --worktree` when the backend and web client must change together. Check both branches and diffs before sending the work for [review](/docs/reviews).

## Find a project again

Open the command palette with Cmd+K and type part of its name. Use `mesa projects discover ~/code` to look for unregistered repositories. If a project is missing, check the [profile](/docs/profiles) and [machine](/docs/machines).
