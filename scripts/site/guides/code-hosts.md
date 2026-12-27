# Remote code sign-in

The SSH connection gives Mesa access to the Linux host. The agent and Git still need their own sign-ins there.

## Check repository access

On the Linux host, run `mesa code`. Compare the repository host, read access and commit identity with the project you intend to change. Check [remote machines](/docs/machines) if the expected project is missing.

## Select the right account

Use [code sign-in](/docs/cli#mesa-code-sign-in) for the intended provider. If accounts overlap, review [the account selected for this project](/docs/cli#mesa-code-use). Confirm the name and email Git will put on a commit.

## Verify before leaving the Mac

Run a read-only task on the host and check its output. Confirm that both the agent and repository are reachable. If a service is unavailable, keep the session local until you have resolved it. Review provider costs before leaving a cloud machine running.
