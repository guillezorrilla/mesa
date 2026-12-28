#!/usr/bin/env bash
# Run only after the hotfix gate in release.yml. The signed checkout stays on the tag.
set -euo pipefail
[[ $GITHUB_ACTIONS == true && $GITHUB_REF_PROTECTED == true && -n $GH_TOKEN ]]
[[ $GITHUB_REF == "refs/tags/$TAG" && $TAG =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ $(git rev-parse HEAD) == "$GITHUB_SHA" && $(git rev-parse "refs/tags/$TAG^{commit}") == "$GITHUB_SHA" ]]
[[ $(gh api user --jq .login) == guillezorrilla ]]
branch="forward-port/$TAG"
repo=$GITHUB_REPOSITORY
title="chore(release): carry $TAG back to main"
body="Review and squash this fix into main. Its release note belongs to $TAG."

# Only the fix belongs on main. Use a disposable index so generated versions,
# signed files and the note from the tagged tree cannot enter the commit.
scratch=$(mktemp -d)
trap 'rm -f "$scratch/index" "$scratch/fix"; rmdir "$scratch"' EXIT
export GIT_INDEX_FILE=$scratch/index
git diff --binary HEAD^ HEAD -- . ':!changes/' > "$scratch/fix"
parent=$(git rev-parse refs/remotes/origin/main)
existing=$(gh api "repos/$repo/pulls?state=all&base=main&head=${repo%/*}:$branch" \
  --jq '.[0] | select(.) | [(.merged_at // .state),.head.sha,.html_url] | @tsv')
if [[ -n $existing ]]; then
  # A retry must reproduce the original port even if main has moved since then.
  read -r state head url <<< "$existing"
  [[ $state != closed ]] || { echo "Closed forward port: $url" >&2; exit 1; }
  metadata=$(gh api "repos/$repo/git/commits/$head" --jq '[.parents[0].sha,.tree.sha] | @tsv')
  read -r parent previous <<< "$metadata"
  git merge-base --is-ancestor "$parent" refs/remotes/origin/main
fi
git read-tree "$parent"
if ! git apply --cached --3way "$scratch/fix"; then
  # Still open a PR so the conflict is visible and can be resolved under review.
  # HEAD^ may itself be a hotfix. Never include its release note or unrelated files.
  parent=$(git merge-base HEAD "$parent")
  git read-tree --reset "$parent"
  git diff --no-renames --name-only -z HEAD^ HEAD -- . ':!changes/' |
    git --literal-pathspecs restore --source=HEAD --staged --pathspec-from-file=- --pathspec-file-nul
  body="$body Resolve the conflict with main before merging."
fi
tree=$(git write-tree)
if [[ -n $existing ]]; then
  [[ $previous == "$tree" ]] ||
    { echo "Inspect the existing forward port: $url" >&2; exit 1; }
  echo "$url"
  exit 0
fi
export GIT_AUTHOR_NAME=guillezorrilla GIT_AUTHOR_EMAIL='55284328+guillezorrilla@users.noreply.github.com'
export GIT_COMMITTER_NAME=$GIT_AUTHOR_NAME GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL
GIT_AUTHOR_DATE=$(git show -s --format=%cI HEAD)
export GIT_AUTHOR_DATE GIT_COMMITTER_DATE=$GIT_AUTHOR_DATE
commit=$(git commit-tree "$tree" -p "$parent" -m "$title")
git -c credential.helper= -c credential.helper='!gh auth git-credential' push origin "$commit:refs/heads/$branch"
gh pr create -R "$repo" --base main --head "$branch" --title "$title" --body "$body"
