// Git text recipes (CONTEXT.md, Skill run): what a `git-text` run is asked to write, a profile
// setting a project's mesa.yaml overrides, with each `{name}` core knows filled in.

/** The commit message recipe Mesa ships; `git.commitMessageRecipe` replaces it. */
export const DEFAULT_COMMIT_RECIPE = `Write the git commit message for the staged changes below.

- First line: what the change does, in the imperative, under 72 characters, with no trailing period.
- Then, only when the first line is not enough, a blank line and a short body saying why, wrapped at 72 columns.
- Match the style of the recent commits when they share one.

Branch: {branch}

Recent commits:
{recentCommits}

Staged files:
{stagedFiles}

Staged patch:
{stagedPatch}`;

/** The pull request recipe Mesa ships; `git.pullRequestRecipe` replaces it. */
export const DEFAULT_PULL_REQUEST_RECIPE = `Write the title and body of a pull request for the branch below.

- First line: the title alone, under 72 characters, saying what the change does.
- Then a blank line and the body, for a reviewer who has not seen the branch: what changed and why, in short paragraphs or a list.
- Name each change the commits make, and nothing the patch does not show.

Branch: {branch}, into {base}

Commits:
{commits}

Patch:
{branchPatch}`;
