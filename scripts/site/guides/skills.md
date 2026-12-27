# Skills and instructions

Use project instructions for rules an agent should always see. Use a skill for a procedure you want to invoke by name.

## Inspect a project

Run `mesa instructions list --project tide-api` and `mesa skills list tide-api`. Inspect the source and scope of each entry before editing. Check what a skill can run and which files it can change.

## Enable and sync skills

Select the skills that belong in the project. [Sync](/docs/cli#mesa-skills-sync) links enabled skills into the project's `.claude/skills` and `.agents/skills` directories and removes other links managed by Mesa. Inspect the checkout after syncing.

## Run a skill

Use [mesa run](/docs/cli#run) for a headless job. Check the agent, project and allowed tools before starting. Read the result, session ID and cost when available. For a shared procedure, see the [company library](/docs/company-setup#shared-skills).
