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
body="Keep this PR in draft until $TAG is published. Review and squash this fix into main. Its release note belongs to $TAG."
remote_git() { git -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"; }

# A push can succeed even when PR creation fails. Reproduce the original commit
# on its original parent before trusting either a PR or a branch left behind.
parent=$(git rev-parse refs/remotes/origin/main)
existing=$(gh api "repos/$repo/pulls?state=all&base=main&head=${repo%/*}:$branch" \
  --jq '.[0] | select(.) | [(.draft and .state == "open"),.number,.html_url] | @tsv')
if [[ -n $existing ]]; then
  read -r draft number url <<< "$existing"
  [[ $draft == true ]] || { echo "Expected a draft forward port: $url" >&2; exit 1; }
  # Later commits may resolve conflicts. The PR must still contain the original port.
  first=$(gh api "repos/$repo/pulls/$number/commits?per_page=1" --jq '.[0] | [.sha,.parents[0].sha] | @tsv')
  read -r head parent <<< "$first"
  [[ $head =~ ^[0-9a-f]{40}$ ]]
else
  head=$(remote_git ls-remote --refs origin "refs/heads/$branch" | cut -f1)
  if [[ -n $head ]]; then
    [[ $head =~ ^[0-9a-f]{40}$ ]]
    git cat-file -e "$head^{commit}" 2>/dev/null || remote_git fetch --no-tags origin "$head"
    parent=$(git show -s --format=%P "$head")
  fi
fi
if [[ -n $head ]]; then
  [[ $parent =~ ^[0-9a-f]{40}$ ]]
  git merge-base --is-ancestor "$parent" refs/remotes/origin/main
fi

scratch=$(mktemp -d)
trap 'rm -f "$scratch/index" "$scratch/fix" "$scratch/want" "$scratch/got" "$scratch/conflicts"; rmdir "$scratch"' EXIT
export GIT_INDEX_FILE=$scratch/index
git diff --binary --no-renames HEAD^ HEAD -- . ':!changes/' > "$scratch/fix"
git read-tree "$parent"
if ! git apply --cached --3way "$scratch/fix"; then
  # Retry against the common ancestor without bringing earlier hotfixes along.
  parent=$(git merge-base HEAD "$parent")
  git read-tree --reset "$parent"
  if ! git apply --cached --3way "$scratch/fix"; then
    # Keep clean three-way results. For adjacent conflicting edits, only recover
    # single-line replacements where neither side moved any lines.
    git diff --cached --name-only --diff-filter=U -z > "$scratch/conflicts"
    [[ -s $scratch/conflicts ]]
    replacements() { awk '/^@@ / { if ($2 ~ /,/ || $3 ~ /,/) exit 1; found=1 } END { if (!found) exit 1 }'; }
    hunks() { sed -E '/^index /d; s/^(@@ .* @@).*/\1/'; }
    while IFS= read -r -d '' path; do
      git diff --no-renames -U0 "$parent" HEAD^ -- "$path" | replacements
      git diff --no-renames -U0 HEAD^ HEAD -- "$path" > "$scratch/fix"
      replacements < "$scratch/fix"
      git restore --staged --source="$parent" -- "$path"
      git apply --cached --unidiff-zero "$scratch/fix"
      hunks < "$scratch/fix" > "$scratch/want"
      git diff --no-renames --cached -U0 "$parent" -- "$path" | hunks > "$scratch/got"
      cmp "$scratch/want" "$scratch/got"
    done < "$scratch/conflicts"
  fi
  body="$body Resolve the conflict with main before merging."
fi
tree=$(git write-tree)
export GIT_AUTHOR_NAME=guillezorrilla GIT_AUTHOR_EMAIL='55284328+guillezorrilla@users.noreply.github.com'
export GIT_COMMITTER_NAME=$GIT_AUTHOR_NAME GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL
GIT_AUTHOR_DATE=$(git show -s --format=%cI HEAD)
export GIT_AUTHOR_DATE GIT_COMMITTER_DATE=$GIT_AUTHOR_DATE
commit=$(git commit-tree "$tree" -p "$parent" -m "$title")
if [[ -n $head ]]; then
  [[ $head == "$commit" ]] || { echo "Unexpected commit on $branch" >&2; exit 1; }
else
  remote_git push origin "$commit:refs/heads/$branch"
fi
if [[ -z $existing ]]; then
  url=$(gh pr create -R "$repo" --base main --head "$branch" --draft --title "$title" --body "$body")
  number=${url##*/}
fi
[[ $number =~ ^[1-9][0-9]*$ ]]
echo "identity=$number $commit" >> "$GITHUB_OUTPUT"
echo "number=$number" >> "$GITHUB_OUTPUT"
echo "$url"
