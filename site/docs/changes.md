# Diffs and review notes

Use review notes to collect changes for your agent before anything goes to the code host.

## Pick the comparison

Open **All changes** with Cmd+Shift+D. Check the base branch. The full comparison includes commits since the common ancestor, staged and unstaged edits and untracked files. Switch to working or staged changes to narrow the review.

## Comment on a line

1. Open a changed file. Pick a line, range or the file itself.
2. Add a note with the expected result. For example, "Keep leading zeros when this station ID goes back to the public API."
3. Review the quoted lines again if another session edited the file. Update notes that no longer apply.

## Send the feedback

Check the destination session. Send open notes together or limit them to one file. After the agent responds, compare the new patch with each request and resolve the addressed notes. For comments visible on a code host, use [pull request drafts](/docs/drafts).
