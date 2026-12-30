# Isolated desktop hotfix

Use this for a single reviewed desktop or CLI fix when main contains work that must
stay out of the stable release. A normal patch from main is simpler when main can ship.
If a newer beta is published, finish that release from main first. Beta clients
also read the stable feed and would otherwise install older code as an upgrade.
The patch and beta recovery option `--after` is unavailable for isolated hotfixes.

## Bootstrap once

Merge the release workflows and protections into main. Have the owner review and apply
`scripts/github/protect.sh`, then check for drift with its `--check` mode. Keep release
approval, owner-only v* tags and the environment's tag-only deployment policy. Give
the release environment a separate `FORWARD_PORT_TOKEN` scoped to Mesa with Contents
and Pull requests write, issued to guillezorrilla. This lets its
PR run normal CI without enabling PR creation or approval for every Actions token.

**First ship a normal stable from reviewed, verified main with these changes.**
A tag runs the workflow in its own tree. An old stable or a beta cannot bootstrap
this path. Never move the old tag, dispatch its old workflow to publish new code,
copy release tooling into a fix, or open the environment to a branch. If main cannot
ship yet, isolated hotfixes are unavailable until that first stable.

## Cut the maintenance branch

With the owner's GitHub login, from a clean, full clone of guillezorrilla/mesa,
check the latest published stable against the release page. The maintenance branch name includes
the **base** tag, including its v. Create it once. If it exists, inspect it and stop
instead of resetting it.

```sh
set -eu
repo=guillezorrilla/mesa
owner_gh() { GH_TOKEN=$(gh auth token --hostname github.com --user guillezorrilla) gh "$@"; }
test "$(owner_gh api user --jq .login)" = guillezorrilla
fetch_mesa() {
  GH_TOKEN=$(gh auth token --hostname github.com --user guillezorrilla) \
    git -c credential.helper= -c 'credential.helper=!gh auth git-credential' \
    fetch --tags "https://github.com/$repo.git" 'refs/heads/*:refs/remotes/origin/*'
}
fetch_mesa
stable=$(owner_gh api "repos/$repo/releases/latest" --jq .tag_name)
git cat-file -e "refs/tags/$stable:scripts/release/hotfix.mjs"
base=$(git rev-parse "refs/tags/$stable^{commit}")
owner_gh api -X POST "repos/$repo/git/refs" -f "ref=refs/heads/maintenance/$stable" -f "sha=$base"
git switch -c "fix/tides-$stable" "$base"
```

Make one commit directly on that base, including the regression test and one new
`changes/<slug>.md` of type `fixed`. Use a lower-case slug with digits or hyphens.
Eligible files are desktop and core source, Rust source and tests, including
`rust/crates/<name>/src` and `rust/crates/<name>/tests`. CLI fixes may include
`.stdin`, `.stdout` and `.stderr` fixtures in `rust/mesa-cli/tests/cases/`. Keep manifests,
CI, build scripts, generated versions, other features and unrelated notes out.
Review the whole diff for scope. Automation cannot tell whether two source edits
belong to the same bug.

Open the PR against the maintenance branch from the start. Both required
workflows record the PR number, base branch and stable SHA in their run names.
Checks from a different base cannot qualify after retargeting.
Push the fix branch and open a `fix(area): description` PR **into maintenance/$stable**.
Run the [project review](../.agents/skills/project-review/SKILL.md) on its final head
against the stable base. Resolve findings and require both Standards and Spec to
pass. Batch fixes, then verify the edits and confirm both verdicts on the final
head before recording its SHA. With a sole writer, GitHub requires zero independent
approvals, just like main. A stricter configured approval count still applies.

Wait for verify and pr-title to pass on that head. Have guillezorrilla squash through
GitHub. In the **squash commit body**, record the passing review on its own line
as `Project review passed for <sha>`, replacing `<sha>` with the full 40-character
PR head SHA. The release command checks the owner's attestation against the reviewed
tree. The owner cannot bypass the maintenance rules. Never push the fix straight to the
maintenance branch. A new stable invalidates the branch. Start again from that stable.

## Release and carry back

Fetch the final squash and tags. Use a clean checkout of the maintenance tip.
The owner needs access to rulesets and rule suite history. Do this within a month of
the merge, while the audit evidence is available.

```sh
fetch_mesa
git switch --detach "origin/maintenance/$stable"
pnpm release hotfix --dry-run
```

Inspect the exact patch tag, SHA and note. Run `pnpm release hotfix` to create the
owner tag. There is no ref argument. Approve only the expected release run after
reviewing the tag, base, PR and successful verification. The read-only Actions token
can check active rules, the merged PR, the owner merge, review record, approvals, tree and checks. Only the owner
can inspect the private bypass list and merge rule suite before tagging.

The approved workflow opens a draft PR before signing, so a failed port stops
publication. Leave it in draft until the workflow verifies the published assets
and marks it ready for review.
Keep the hidden `mesa-forward-port` comment at the end of the GitHub release notes.
It pins the PR number and original commit. The next release from main checks that
this exact PR merged and its merge is in the release. Add conflict resolutions as
new commits so retries can still verify the first commit.
Review the automated `forward-port/vX.Y.Z` PR to main. Resolve any conflicts there
and squash it through normal checks. It carries only the fix. Its note belongs to
the hotfix section already in published history. Do not add a duplicate change file.
If PR creation failed after a push, retry the tag run. It checks the existing commit
against the original parent before reusing the branch, even if main advanced.
On conflict the script retries a three-way application on the common ancestor.
It keeps clean results. For remaining conflicts it accepts only single-line
replacements at the same offsets when neither side moved any lines. Ambiguous
changes stop the run for inspection. Never force-push.
Dispatching the current, already published hotfix checks the tag, stable parent,
pinned PR, public asset inventory, checksums and manifest against the public signatures. It
exits before any build, approval, signing or write. If publication succeeded but
marking the PR ready failed, rerun failed jobs on the same current run to complete
that step without signing again. If superseded, dispatch the current tag for the
read-only checks and mark the pinned draft ready after they pass.
