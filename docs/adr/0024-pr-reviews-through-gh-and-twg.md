# ADR-0024: PR reviews read and draft through gh and twg

Status: accepted
Date: 2026-10-13

## Context

PR reviews (#785) list the pull requests that need the person across projects, start a review session on one, and leave the review as drafts the person submits. Projects live on GitHub or on Bitbucket Cloud, sometimes both in one profile. Mesa already reaches GitHub two ways: the `gh` CLI (Repository insight, PR events) and the GitHub App Connection through the OAuth broker (ADR-0014, tickets). Bitbucket has neither; Atlassian's Teamwork Graph CLI, `twg`, reads Bitbucket Cloud pull requests and creates pending (draft) comments (`twg bitbucket pull-requests comment create --pending`).

## Decision

- A project's provider comes from its `origin` remote: github.com is GitHub, bitbucket.org is Bitbucket Cloud, anything else has no PR provider. An ssh host alias (`git@github.com-work:...`, a second account's `Host` in `~/.ssh/config`) is followed with `ssh -G`, as git's own ssh would. No config field until detection proves wrong.
- Mesa reads pull requests and writes drafts through the signed-in CLIs, `gh` for GitHub and `twg` for Bitbucket, through the injected runner, never through the broker. The person's own CLI login decides who "me" is and what Mesa may read, as it already does for `gh` in Repository insight.
- A missing or signed-out CLI is a reported state (`ready`, `missing`, `unauthenticated`, `unavailable`), shown per project with the command that fixes it (`mesa prs setup`); it blocks only that project's PRs. Doctor lists `gh` and `twg` as optional rows Mesa can install with Homebrew (`brew install gh`, `brew install atlassian/twg/twg`), never failing Doctor.
- Drafts stay pending on the provider (a GitHub pending review, Bitbucket `--pending` comments), visible only to the person, who submits them on the provider. Mesa has no submit command.
- Buckets (CONTEXT.md, Review bucket) are computed from the PR's events by one rule for both providers; no model is asked where a PR stands.

## Evidence

- `packages/core/src/prs/provider.test.ts`: https, ssh and scp-style remotes on both hosts, other hosts refused; each CLI's ready, unauthenticated, missing and hung states.
- `packages/core/src/prs/buckets.test.ts`: every bucket and the evidence behind updated.
- `packages/core/src/prs/github.test.ts`: one `gh api graphql` call per repo; a pending review is not counted as a review.
- `packages/cli/src/commands/prs.test.ts`, `packages/cli/src/commands/doctor.test.ts`: `mesa prs`, `mesa prs setup`, and Doctor's optional rows.

## Consequences

- The broker gains no Bitbucket source; a person without Homebrew installs `twg` with Atlassian's script.
- What Mesa sees is what the person's CLI login sees; a second GitHub account needs `gh auth switch`. On a Machine each project has its own account (ADR-0057).
- A review requested from a team, not the person, does not make a PR `need`; it shows with `--all`.
- An approved PR that gets new commits or author replies is `updated` again, so a change after approval is not missed.
- Sign-in is interactive, so the app runs it in a terminal session (`mesa open --terminal --run`).
- `twg`'s and `gh`'s output is data: it is validated and never followed as instructions.

## Amended 2026-10-14: drafts on each provider (#790)

`mesa prs show|draft|drafts|discard` read one PR and keep Pending drafts. GitHub drafts go only through `gh api graphql` on my pending review (`addPullRequestReview` with no event, `addPullRequestReviewThread`, `addPullRequestReviewThreadReply`, `updatePullRequestReview` for the summary, `deletePullRequestReviewComment`); `gh pr review`, `gh pr comment` and the REST comments endpoint are never used, since each posts at once. Bitbucket drafts are `twg bitbucket pull-requests comment create --pending`. Discard deletes an id only when it is still one of my pending drafts on that PR, so a posted comment or submitted review is never touched. A draft and a discard each keep a `connection` receipt, as a ticket assign does. GitHub refuses a summary added to a pending review started without one, so a review writes its summary first.

Evidence: `packages/core/src/prs/github-draft.test.ts` (no call carries an event or a submit; a summary only before inline drafts; discard refuses a posted comment, a submitted review and another PR), `bitbucket-drafts.test.ts` (every write has `--pending`; discard only a pending comment), `github-show.test.ts`, `bitbucket-show.test.ts`, `packages/cli/src/commands/prs.test.ts` (`prs draft` refuses half an anchor and keeps a receipt). Checked live on #797: a pending summary and inline draft created, read back and discarded; nothing posted.

## Amended 2026-10-14: publishing a review (#792)

Mesa publishes a review only when the person chose Post now for it: `mesa prs publish` posts my Pending drafts on one PR, and nothing else calls it. On GitHub it submits my pending review through `gh api graphql` with `submitPullRequestReview(input: {pullRequestReviewId, event: COMMENT})`; the event is a literal in the mutation, so a publish can never approve or request changes, and with no pending review it writes nothing. Bitbucket's API cannot publish a pending comment, so each of my pending comments is posted again with `twg bitbucket pull-requests comment create` without `--pending`, same text and anchor (a reply to a draft posted in the same publish answers the posted comment), and its pending copy is then deleted with `comment delete --yes`. The summary goes first, then inline comments, then replies. A failure stops the publish and reports how many drafts were posted; the pending copy of an unposted draft stays. The review prompt (`prs/review-prompt.ts`) asks for a recommendation as text only and writes only through `mesa prs`.

`mesa prs publish` runs only from a live session (not ended) of the same project whose review is that PR in Post now mode; anything else is refused before a provider call. Post now is refused at start while I already have pending drafts on the PR, since a publish posts the whole pending review and would post drafts the agent did not write. A resumed review session keeps its review but drops back to drafts: Post now was the yes for that run only.

Evidence: `packages/core/src/prs/github-publish.test.ts` (one submit, event COMMENT, no APPROVE or REQUEST_CHANGES; nothing pending writes nothing; a failed submit is reported), `bitbucket-publish.test.ts` (every post without `--pending` followed by the delete of its pending copy; a reply to a pending draft remapped to the posted id; only my own undeleted drafts; failures reported with the count posted), `review-prompt.test.ts` (round 1 and 2, drafts and post; earlier threads fenced as untrusted). `SubmitPullRequestReviewInput` was checked against GitHub's schema (`pullRequestReviewId`, `event`, `body`, `pullRequestId`). `packages/cli/src/commands/prs.test.ts` (publish refused from a drafts session, another PR, another project and an ended session, with no provider call; allowed from a live Post now session), `review-start.test.ts` (Post now refused over pending drafts), `sessions/start/resume.test.ts` (a resumed review is back in drafts).

## Amended 2026-10-14: the guard and comment verdicts (#803)

A Claude review session (a record with `review`) starts, resumes and forks with Claude Code's own deny rules, one `--disallowedTools=` word: `Bash(gh pr review:*)`, `Bash(gh pr comment:*)`, `Bash(gh pr merge:*)`, `Bash(gh api:*)`, and `approve`, `merge`, `decline`, `request-changes` and `comment create` under `twg bitbucket` and `twg bb`, each with `pull-requests` and `prs`. These stop the direct `gh` and `twg` write commands only: a wrapped call (`bash -c`, `xargs`), a raw HTTP call or an MCP tool is not matched, and the review prompt is what forbids those. Reads and `mesa` stay allowed, other sessions start as before, and Mesa's global hooks are unchanged; a blocked call is refused inside the session and keeps no receipt. A fork of a review stays a review, dropped back to drafts as a resume is; a handoff's successor is a plain session. Codex has no pre-tool switch, so a Codex review session is guarded by its prompt only, which `mesa prs start` (`guard: 'prompt'`) and the PR detail say. A review session cannot run in the background. A re-review records each earlier thread's Comment verdict with `mesa prs verdict`, only from a live review session of that PR; Mesa keeps them in `~/.mesa/<profile>/prs/<project>/<number>.json`, the latest per thread winning, and `mesa prs show` carries them.

Evidence: `packages/core/src/sessions/start/open.test.ts` (a Claude review session starts and resumes with the deny word, every rule listed; a plain session and a Codex review session have none), `fork.test.ts` (a fork of a review keeps the deny word and drops to drafts), `packages/core/src/prs/verdicts.test.ts`, `packages/cli/src/commands/prs/prs.test.ts` (a verdict from another PR's session or with an unknown state is refused; one is kept for the session's round), `apps/desktop/src/features/prs/pullRequest/threads/threads.test.tsx` (verdict labels), `pullRequest/PrScreen.test.tsx` (the bar), `start/startReview.test.tsx` (the prompt-only note).

## Amended 2026-10-14: the review goal is a wrapper around /code-review (#824)

A review session's goal is what a person would type: `Run /code-review on PR #<n>.`, then how to add the findings (`mesa prs draft <n> --path <file> --line <n> --text "..."` and a summary), a verdict line on a re-review, `mesa prs publish <n>` in Post now only, and `Comment only through these commands; never approve or merge.` The earlier goal spelled out a review method of its own, so a Claude session followed it instead of its review skills. The goal now carries no provider text at all (no title, author or earlier threads: the review reads the PR itself), so it needs no untrusted-text fence; the guard and the one-line rule above still stop the other routes. The session's `mesa` is the Mesa that started it, first on its window's PATH (`~/.mesa/<profile>/bin/mesa`), and `prs draft`, `publish` and `verdict` take the number alone there, the project being the session's.

Evidence: `packages/core/src/prs/review-prompt.test.ts` (the whole drafts prompt; Post now adds publish, a re-review the verdict line, the rule stays last), `packages/core/src/sessions/window/mesa-shim.test.ts` (a bare `mesa` in the window runs the build that started it), `packages/cli/src/commands/open.test.ts` (the window's PATH starts with the profile's bin), `packages/cli/src/commands/prs/prs.test.ts` (publish by number from the review session; the number alone outside a session asks for the project).

## Amended 2026-11-10: a score bar on drafts and a reuse axis in the goal (#875)

A review session scores each finding 1-10, how sure it is and how much it matters, and passes it as `mesa prs draft --score`. Core drops a scored finding under `DRAFT_BAR` (7, in `prs/reader.ts`) before any provider call and says so (`{ drafted: false, score, bar }`, exit 0); a drafted one keeps its score in the receipt's inputs. A draft without a score (a summary, a reply, one a person leaves by hand) is drafted as before. The bar lives in core, not only in the goal, because `/code-review` resolves to a different skill in each project and a session's own filter was uneven: one past review posted small style and test-helper nits while leaving out a real behaviour change. The goal gains one line asking, besides bugs, for code the PR could reuse, simpler forms, duplication and modules doing more than one job, since a project's review skill may look only for bugs. The goal stays a short wrapper (#824): two lines, no review method.

Evidence: `packages/core/src/prs/review-prompt.test.ts` (the whole drafts prompt with the axis and `--score`), `packages/cli/src/commands/prs/prs.test.ts` (score 8 drafted with the score on its receipt; 6 drafts nothing; 0, 11 and 7.5 refused; no provider call for any of them).

## Amended 2026-11-10: the review voice (#878)

A review session writes its drafts in the person's Review voice (CONTEXT.md) when the profile has one: `prs/voice.md` (`paths.prVoice`), read when `prs.start` builds the goal (`reviewGoal`) and added to the goal after the draft lines as `Write every comment in my voice, as described here:` and the file's text. The text goes in the goal, not its path, so an unattended session never stops to ask for a read outside its worktree. It is the person's own text, so it needs no untrusted-text fence, and the goal is otherwise the same short wrapper. The guide is profile data because each person writes differently and the repo is public; Mesa ships no default. `mesa prs voice` and a Settings row show the file and whether it is set; the person edits it in their editor.

Evidence: `packages/core/src/prs/review-prompt.test.ts` (the voice lines after the draft lines, before the re-review line, the guard last; none without a voice; `reviewGoal` reads the file), `packages/cli/src/commands/prs/prs.test.ts` (`prs voice` with and without the file), `apps/desktop/src/features/settings/sessions/ReviewVoiceRow.test.tsx` (Set and Not set).

## Amended 2026-11-11: merging a pull request (#1071)

Mesa merges a pull request the person asks it to: `mesa prs merge <pr> [--squash|--merge|--rebase] [--yes]`, the PR screen's Merge, and later the phone (#1064), all through `prs/merge.ts`. It is GitHub only, through `gh pr merge`, squash by default. Before merging it reads the PR's state, `mergeable` and head commit's check rollup in one `gh api graphql` call: a merged or closed PR is refused; one that conflicts with its base, or has any failing check (required or not, the stricter reading), is refused until the caller confirms (`--yes`). The merge is `gh pr merge <n> --repo <owner/name> --<method> --match-head-commit <sha>`, so a push after the read fails it rather than merging unseen commits, and never `--admin`, so branch protection stands; whatever else GitHub refuses (a draft, a blocked or behind branch, a conflict the caller confirmed) comes back as gh's own error. A review session may never merge: it reads untrusted PR text, so `mesa prs merge` from a session whose record has `review` is refused before any call, on top of #803's deny of `gh pr merge`. Each merge keeps a `merge` receipt naming the PR, the method and the caller: the Caller's session, else `cli`, `app` or `phone`, with `confirmed` when the person overrode a refusal.

Evidence: `packages/core/src/prs/merge.test.ts` (each method at the head read, no `--admin`; failing checks and a conflict refused until confirmed; a closed PR refused; a URL resolved to its registered project; Bitbucket refused; gh's own refusal reported; a review session refused with no gh call), `packages/cli/src/commands/prs/merge.test.ts`, `apps/desktop/src/features/prs/merge/merge.test.tsx`. Run live on 2026-11-11 against a throwaway private repo: squash, merge with `--yes` over a failing commit status, rebase, a URL, a merged PR and a conflict refused, a confirmed conflict failing with gh's "not mergeable", and the app's Merge sending `prs merge --caller app --rebase`.

## Amended 2026-11-13: resolving a thread, and the phone (#1064)

A person resolves one of their review threads, or opens it again: `mesa prs resolve <project> <number> <thread> [--reopen]`, Resolve and Reopen on the PR screen's threads, and the phone's PR screen, all through `prs/thread-resolve.ts`. It is GitHub only, through `gh api graphql` (`resolveReviewThread`, `unresolveReviewThread`); Bitbucket is refused. It first reads which pull request the thread is on and refuses a thread on any other, so the receipt names the PR it changed. Like a merge, it is never done by a review session, which reads untrusted PR text; the person does it.

The phone (#1064) follows the rules above rather than adding its own. It starts a review session in Leave as drafts or Post now, and under Post now the session publishes its drafts as before; the phone never publishes, and verdicts stay the review session's (shown on the phone's threads). A reply in a thread is a Pending draft (`mesa prs draft --reply-to`). A merge from the phone is `prs/merge.ts` with the caller `phone`; when core refuses it until confirmed (a conflict, or a check failing since the screen read the PR), the phone asks the person and sends the yes.

Evidence: `packages/core/src/prs/thread-resolve.test.ts` (resolve and reopen, one mutation each with a receipt; Bitbucket refused; a thread on another PR or an id that is no thread refused before any write; a review session refused with no gh call), `packages/cli/src/commands/prs/resolve.test.ts`, `apps/desktop/src/features/prs/pullRequest/threads/threads.test.tsx`, `packages/core/src/phone/serve/prs.test.ts` (each phone call through core as the phone; a refused merge comes back as the refusal). Run live on 2026-11-13 against a throwaway private repo from the phone on a simulator: a thread resolved and replied to, the draft discarded, a failed commit status sent to the session on the branch, a review session started, and a merge over a failing check after Merge anyway.

## Amended 2026-12-24: checks, their logs, and sending them to an agent (#1569)

Beside a session, Mesa shows its branch's pull request with every check and comment, through the same two CLIs (`rust/mesa-core/src/prs/checks/`). `mesa prs checks <project> [number] [--branch <branch>]` is one GraphQL call on GitHub; on Bitbucket it is `twg`'s pull request with its comments and build statuses, and one `pipeline get` for each Pipelines status, for its steps. `mesa prs log <project> <log>` prints the last 2,000 lines of one finished GitHub Actions job or Bitbucket step.

A comment or a log goes to an agent only when the person asks: `mesa prs send <session> <number> --comment <id> | --log <ref>`. Core reads it again from the provider rather than take text from the caller, cleans it, then puts it inside the untrusted-text fence, and delivers it through the review send, with its guardrail and its receipt, under the review kind `pull-request`. Nothing is written to the provider by these three: no re-run, no resolve, no reply.

`mesa prs create <project> --title <title> [--body] [--base] [--draft] [--checkout]` (`prs/create.rs`) is the one that writes. It pushes the checkout's branch to origin under the branch's own name, never to its upstream, as a worktree's upstream can be the base itself, then runs `gh pr create` or `twg bitbucket pull-requests create`. A checkout on no branch, on the base, or with no commits past the base is refused before the push. The branch and the words pass the guardrail first, and the pull request keeps a receipt. An advisor never runs it.

Evidence: `rust/mesa-cli/tests/app_pr_checks.rs` (GitHub checks and log, no pull request, a Bitbucket pull request with a failing pipeline and its step's log, a comment and a log sent fenced), `rust/mesa-cli/tests/app_pr_create.rs` (made on each provider, and the refusals), `apps/desktop/src/features/sessions/pane/checks/ChecksColumn.test.tsx` and `pane/git/GitPanel.test.tsx`. Fakes only: neither the Bitbucket step log nor its bot accounts were read from a real pipeline.

## Amended 2026-12-25: every thread, ranges, and an edited draft (#1694)

`mesa prs show --json` lists every inline thread in `threads` with all its comments, not only mine with the last reply, and what sits on no line in `conversation`. One list with `mine` on each, rather than a second list, so a thread has one shape; what is about the person (progress, verdicts, the next round's prompt, the phone) keeps to `mine`. GitHub's threads are paged by the hundred. The words are untrusted: they are given as data, the CLI's text and the phone show only the person's own threads as before, and none of them goes in a prompt.

`mesa prs draft` takes `--from` (a range's first line) and `--side old`. Mesa does not judge a place itself, as each provider has its own rule for lines outside the diff: it asks, and says the provider's refusal as one. GitHub answers such a place with a null thread; the pending review started for it is then deleted if it is still empty, as GitHub takes no summary in a review started without one.

`mesa prs edit-draft` changes one of my Pending drafts, checked as a discard checks it. GitHub edits it in place (`updatePullRequestReviewComment`, or `updatePullRequestReview` for the summary). Bitbucket's `comment update` "modifies a live comment" by twg's own help, which does not say that a pending one stays pending; a draft posted by mistake cannot be taken back, so Mesa makes a pending copy on the same lines first and deletes the old one after. A draft that another of my drafts answers is refused there, as the answer would lose what it answers.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (both providers with fakes: threads in full over two pages, verdicts on mine only, a deleted first comment, ranges and old lines, a refused place, an edit's order of calls, a posted comment and another person's draft refused). The fields were checked against GitHub's schema, Bitbucket's published one (`inline.start_from`, `start_to`) and `twg` 1.6.0's help. Not run on a real pull request; Bitbucket sends `inline.outdated` without documenting it, so a thread without it reads as not outdated. twg's words for a refused place were not seen either: a failure that names the line, the path or the diff is said as a refused place, and any other (a sign-in, the network) as itself. A GitHub thread is read to its first 100 comments, the conversation to its last 100.

## Amended 2026-12-25: the list is a queue (#1693)

A row of `mesa prs` also says whose turn it is and why, decided in `rust/mesa-core/src/prs/queue/` from the bucket (CONTEXT.md, Review bucket), with its threads, checks, reviewers, size, conflict and my unsent drafts. A fact the provider did not give is null and never fails the list, and a pull request is `ready` only on facts that are known.

GitHub stays one GraphQL call per repository: checks are counts by state rather than each check, and `--done` adds a search (`is:closed reviewed-by:@me`, 30 at most) to the same call. A call may give at most 500,000 nodes, which 50 open pull requests half use. An answer in which GitHub holds back only some fields is read, not refused. On Bitbucket the batch that has the comments has the build statuses and my pending comments too; the size (`diffstat`) and conflicts (`conflicts`) are a call each per listed pull request, 8 side by side, 20 s each, for the first 25 of a repository. `--done` is one query per closed state; one that fails leaves the closed pull requests out, not the open ones. A team asked for a review is not among the reviewers, as reading its name needs a scope (`read:org`) a token may not have, and GitHub then refuses the whole call.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (each turn and reason on GitHub in one call, a Bitbucket row, one whose own reads fail). The GraphQL query ran read-only on a public repository on 2026-12-25; the shape of `twg`'s `conflicts` answer comes from its code, not from a real pull request.

## Amended 2026-12-25: a usual choice per project (#1695)

Post now was a yes for one start, behind the arrow of Start review. The owner wants both (2026-12-25): a choice per project, which a review bot will follow later, and a choice per pull request for the person. So a project has a Usual review choice (CONTEXT.md), drafts or post, drafts until the person changes it: `mesa prs defaults <project> [--review drafts|post]`, or the tick in the menu of Start review. `mesa prs start` follows it; `--drafts` and `--post` are the choice for one start, and its answer says which mode ran.

- It is kept in the profile, in `tickets.yaml` with the project's Ticket start defaults, not in `mesa.yaml` with its overrides (ADR-0013): posting is done in the person's name, so a repository, or a teammate's commit, never chooses it.
- A review session cannot change it, as it reads untrusted pull request text, nor can an advisor.
- The refusals above stand for a usual post too. Over the person's unsent drafts, or with an agent other than Claude, the start is refused with the reason and never quietly leaves drafts.
- The app passes the mode its button names, and the phone the one the person picked, so a new review runs as it was pressed even when the project's choice changed meanwhile. One already running the other way is opened as it is, and the PR screen says so.
- A resumed or forked review still drops back to drafts, and a publish is still a comment, never an approval or a merge.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (the choice read, set and refused to a review session, apart from the ticket defaults; a start with nothing set, with a usual post, and with `--drafts` over it; `--drafts` with `--post` refused; a usual post refused over a pending draft and for Codex, with no session made), `apps/desktop/src/features/prs/start/ReviewStartButton.test.tsx` and `startReview.test.tsx`. Fakes only: no review was posted to a real pull request.

## Amended 2026-12-25: one file at the head, and the review screen (#1698)

`mesa prs file <project> <number> --path <path>` gives one file's text as it is at the pull request's head, so a reader sees what a diff leaves out without a checkout. GitHub answers it in one GraphQL call on `refs/pull/<n>/head`; on Bitbucket `twg` reads the pull request for its head commit and the repository it comes from, a fork's too, then `repo file` at that commit. A file over 512 KiB, or not text, is a usage error the screen says in the file's place. The text is untrusted, and is shown plain in the read-only editor.

`mesa prs show --json` also says `draft` and `conflict` (null when the provider did not say; one more call on an open Bitbucket pull request), and `mesa prs defaults --json` the draft bar, for the screen to show.

The screen draws the threads with the shared diff's line slots, which now take a line of either side. It decides nothing about a pull request itself: `mesa prs show` marks each thread `answered` by the rule the list counts replies with.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (a file on each provider, a fork's head, one too large, not text and missing), `apps/desktop/src/features/prs/pullRequest/changes/changes.test.tsx`. The answer of `twg bitbucket repo file` was checked read-only on a public repository on 2026-12-25; the rest runs on fakes.

## Amended 2026-12-25: a person finishes a review from Mesa (#1696)

Mesa never submitted a review. The owner allows it for the person's own press only (2026-12-25, #1691): `mesa prs finish <project> <number> --as comment|approve|changes [--text]`. An agent still never approves, requests changes, submits or merges. Finish and `mesa prs keep` are refused before a provider call wherever `MESA_SESSION_ID` is set, so in a review session, a plain one and a bot's, and in Claude Code's own shell outside Mesa (`CLAUDECODE`). `Bash(mesa prs finish:*)` joins the deny rules of a review and of an advisor. As with those rules, an agent that clears its environment or wraps the call gets past, and the review prompt is what forbids that. `mesa prs publish` is unchanged: its event is still a literal COMMENT, and it sends what its own review wrote.

A review session's drafts sit on the provider beside the person's, and a submit sends them all. So Mesa records each draft an agent's session writes as a Finding (CONTEXT.md), in a file of its own beside the verdicts, as an older Mesa rewrites that one whole. The rule is any agent, Claude Code outside Mesa too, and not only a review's, as the point is that nothing an agent wrote goes out before the person keeps it. The record is written before the provider's call and gets the draft's id after it, so a draft whose answer never came is known by its words. One lock per pull request is held through each draft and each finish, so no finding lands between a finish's look and its submit.

- **Held back.** Finish saves the words and place of each undecided finding, deletes its pending copy, then submits. GitHub has one summary per review, so an agent's paragraphs are cut out of it and the person's stay; when they no longer read as the agent wrote them, the whole summary is held back.
- **GitHub** submits with `submitPullRequestReview` and the verdict as its event, or `addPullRequestReview` with an event when nothing is pending. `--text` follows the person's own summary in its body.
- **Bitbucket** has no review to submit. `twg bitbucket pull-requests approve` or `request-changes` goes first, then the text, then each draft as a publish posts it. The verdict is the step most often refused, and with nothing out yet all of it can be sent again. The steps are not one transaction, so a failure says which were sent.
- **Refused before any write:** a comment or a request for changes with nothing to send, any verdict but a comment on the person's own or a closed pull request, a draft of theirs that answers an undecided finding, and on GitHub 100 pending drafts or more once there are findings, as one read gives 100.
- The receipt keeps the verdict and the counts, with the text out of its command line too.
- Drafts a review session left before this version have no record, so they count as the person's own.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (`prs_finish_*`: the order of calls on both providers, a finding held back, listed and kept again, a summary with both people's words, each way to decide, the refusal in a review session, a plain one and Claude Code outside Mesa with no provider call, a refused submit and a refused approval). Fakes only: no review was sent to a real pull request. The answer of `twg`'s `approve` and `request-changes` comes from its 1.6.0 code.

## Amended 2026-12-25: only what changed since my last review (#1701)

`mesa prs diff <project> <number> --since-review` compares the head I last reviewed with the head now. Git does it in the project's own checkout, for both providers alike: a provider's compare counts what a merge of the base brought in as the branch's changes, and does not follow a rebase. It asks origin for the base's tip, as the one GitHub names can be older than what was merged into the branch, and fetches what the checkout lacks, as objects alone: no branch, tag or `FETCH_HEAD` changes. The left side of the diff is the reviewed commit with the base the head now has merged in (`git merge-tree`), so what came from the base is on both sides. Where the two conflict the left side keeps the reviewed lines, so how the author settled it shows. Commits are counted without merges and without those a rebase only moved.

The reviewed commit is the provider's when it has one: a GitHub review names it, except one that is only an answer in a thread, and on Bitbucket `twg`'s `pull-requests activity` says which commit was the head when I last approved, asked for changes or commented on a line (one more call per pull request I wrote on). Else it is the head `mesa prs finish` read when it last sent my review, kept in the profile (`prs/<project>/<number>.reviewed.json`), as a Bitbucket review of text alone leaves only a comment in the conversation. Else it is the head of the last review session that is through and began before my last word. When that commit is gone, or git cannot reach origin, the whole diff comes back from the provider with why. Bitbucket shortens the hashes in its activity, which git cannot fetch by: after a force push there, a reviewed commit the checkout never had counts as gone.

Evidence: `rust/mesa-cli/tests/app_prs.rs` on real git repositories (a merge of the base touching the same file, a rebase, a merge taken out again, a commit gone, origin out of reach, a session's head, a Bitbucket fork), `apps/desktop/src/features/prs/pullRequest/changes/nextRound.test.tsx`. The shape of the activity and GitHub's stale base were read on public repositories on 2026-12-25. No fetch from a real provider was run.

## Amended 2026-12-25: writing in the app (#1699)

The PR screen writes Pending drafts on lines and in threads and finishes the review, through `mesa prs draft`, `edit-draft` and `finish`; except on Since your review it has no rule of its own for a place, and shows a provider's refusal where the words are.

- What is being written is kept on this Mac, per profile and pull request, from the first key until it is saved or cancelled: a refresh, a visit elsewhere, a failed save and a failed finish leave it. A comment remembers the head its lines are of: after a push it waits for the person to say it is still there. The verdict is not kept, so an approval is picked each time.
- On Since your review the old lines are of the reviewed commit, not of the base, so a comment on one would land on another line: an old line there leads to All changes instead. A new line is looked for in all the changes before a comment on it can be saved, as that diff is the one the provider takes comments on.
- An undecided finding is not a draft of the person's there. Finish review counts it apart, with the ones held back, as not sent. Its own card came with #1700, below.
- `mesa prs show --json` gives my `verdict` by the list's rule, so the screen says it after a finish.

Evidence: `apps/desktop/src/features/prs/pullRequest/writing/writing.test.tsx`, `rust/mesa-cli/tests/app_prs.rs` (`prs_show_says_my_verdict`), and the app on a throwaway profile with faked providers. No comment or review was sent to a real pull request.

## Amended 2026-12-25: deciding on findings, and asking about a line (#1700)

The PR screen shows each undecided finding on its line, or in the thread it answers, with its score, and Keep as my comment, Edit and Discard, which are `mesa prs keep`, `edit-draft` and `discard`. While a review session of the pull request works, the screen reads it again every 10 seconds, and once more when the session is through. A finding held back names the head its lines are of (`finding.head` in `mesa prs show --json`): after a push it is on no line, as the same number may be other code.

`mesa prs ask <project> <number>` puts a question about lines (`--path --line [--from] [--side] --text`), or the summary of my review from my own drafts (`--summary`), to the agent the project reviews with, on its subscription (ADR-0004). What it needs is read first and given to it, as untrusted text in fences: the lines, the file around them, its changes and the threads there. The agent is held to answering by how it is started, not by its prompt (`rust/mesa-core/src/agents/ask.rs`):

- Claude Code runs with no tools at all (`--tools ""`), no MCP servers and no settings, so no hooks and no plugins.
- Codex has no switch for every tool. Its shell is off, and its sandbox denies every file and the network to what stays. `--strict-config` makes a Codex that does not know one of these settings refuse to run.
- Antigravity has no such switch, so an ask in its projects is refused, with the reason under the question. (Replaced by #1912, below.)
- It is no Mesa session: no record, no tmux window, no transcript (`--no-session-persistence`, `--ephemeral`). Claude Code lists even such a run among its running sessions, which the board reads, so asks run in a folder of their own, `~/.mesa/<profile>/asks`, and the board leaves that folder out. Naming a session by itself goes the same way.

Mesa keeps no answer and writes no receipt; the app keeps one on this Mac until the person closes it or makes it a comment. Nothing is sent by an ask. One that fails, takes over 120 seconds, or read a newer head than the screen shows says so where the question is, and the question stays.

A finding held back on lines that may be other code now is left out of Keep all: the person keeps it by itself. A row of `mesa prs` says how many findings are `undecided`, from Mesa's own record, so the list offers Decide only when there is something to decide.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (`prs_ask_*`: the arguments each agent is held by, the fences, no session, record or provider write, each failure), `findings/findings.test.tsx` and `asking/asking.test.tsx` in `apps/desktop/src/features/prs/pullRequest/`. On 2026-12-25 both CLIs were run for real with these arguments and invented text: Claude Code started with an empty list of tools and MCP servers, wrote no file and left no transcript; Codex 0.179.0 could not write a file, list a folder or read `/etc/hosts`. No finding was decided on a real pull request.

## Amended 2026-12-25: a question can be cancelled, and who wrote a finding (#1711)

- **Cancel.** `mesa prs ask ... --id <name>` keeps an empty file of that name in `~/.mesa/<profile>/asks` for as long as it runs, and `mesa prs ask <project> <number> --cancel <name>` removes it: the ask sees it gone and ends its agent as at its timeout. So a cancel is one more command, which works on a machine as on this Mac, and the app needs no hold on the process. In the app it is the field's Cancel while the question runs; the question stays in the field. Write it from my comments has no Cancel yet.
- **Review voice.** The summary written from my drafts is asked for in the Review voice, as a review session's drafts are.
- **Who wrote a finding.** A finding's record keeps the agent its session ran, so a project that changes its agent does not rename what the other one wrote. One without it, from before, is shown as the project's agent's.
- **The record of a finish** was reviewed. A failed one leaves none. It now keeps when it was made: on Bitbucket an approval from an earlier round counted over a later finish of text alone, and the later one counts now. A finish that sends only answers in threads records nothing, as those are no review. The head kept is the one read at the finish, which may be newer than what the person's screen showed.
- **The phone** offers a review's two ways in the desktop's words (`REVIEW_WAYS`), and a woken review stays in the mode it was started in, as before: a wake is the same run, a resume is not.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (`prs_ask_ends_when_it_is_cancelled`, `a_finding_names_the_agent_that_wrote_it`, `prs_finish_with_answers_alone_records_no_review`, `prs_diff_since_review_on_bitbucket`), `rust/mesa-cli/tests/app_wake.rs`, `asking.test.tsx`, `findings.test.tsx` and `apps/mobile/src/features/prs/reviewText.test.ts`. Fakes only: no real agent was cancelled.

## Amended 2026-12-25: merging and resolving on Bitbucket too, the repository's way (#1715)

Merging (#1071) and resolving a thread (#1064) were GitHub only, squash was Mesa's default whatever the repository's, and Merge was offered to a person GitHub then refused. Both now work on either provider.

- **On Bitbucket** a merge is `twg bitbucket pull-requests merge --merge-strategy <strategy> --wait`, and a thread is `comment resolve` or `comment reopen` on its first comment, once `comment get` found that comment on that pull request.
- **The way it goes in** is the default the provider names: `viewerDefaultMergeMethod` on GitHub, `default_merge_strategy` of the target branch on Bitbucket. A method not allowed is refused with the allowed ones named. `twg` 1.6.0 merges with a merge commit, a squash or a fast-forward only, so a branch whose default is another strategy sends the person to Bitbucket; Mesa does not pick a different one for them.
- **Who may merge** is `viewerPermission` on GitHub. On Bitbucket the pull request's own merge checks say it (`mergeability`, `current_user_permission_check`), and for the list one `repo query --role contributor` per repository, so the list has no call more per pull request. A person who may not sees no Merge and no Ready to merge. When it did not read, the button stays and the provider decides.
- **What blocks it** is said before the person confirms, and `mesa prs merge` refuses with it until `--yes` (`refused: "blocked"`). GitHub's reasons are put together from `mergeStateStatus`, the review decision, the required checks and the open conversations; where none of these explains a blocked pull request, Mesa says the rules are not met and that GitHub's page has which. Bitbucket's are its merge checks that say `blocking`. A yes adds no power: there is still no `--admin`.
- **The head.** The app passes the head the person was shown (`--head`), to a merge and to a finish; when the branch moved nothing is done and Mesa says so (`refused: "moved"`). A merge on GitHub is held to it with `--match-head-commit`, and a review with nothing pending with `commitOID`.
- **Only a person** (replaced by #1725, below). Merge and resolve had the guard of a finish. `Bash(mesa prs merge:*)`, `Bash(mesa prs resolve:*)` and `twg`'s `comment resolve` and `comment reopen` join the deny rules.

Left open:

- `twg` cannot hold a merge to a head. Mesa reads the head again right before it asks, so a push in the moment between that read and Bitbucket's merge can still go in unseen. Bitbucket's approval and comments, and a pending review submitted on GitHub, are not held to a head either.
- A Bitbucket merge that takes over 90 seconds goes on without Mesa, which says to look at the pull request and keeps no receipt for it.
- The target branch is found by part of its name among 500, as `twg` has no read of one branch. Not found, a merge asks for its method, and the app offers each one `twg` has.
- The Bitbucket list knows only that a person may write to the repository. One whom a branch restriction keeps from merging still sees Ready to merge there, and is told as the merge is opened.
- After a push, See what is new shows what came since the person's last review. On a first review there is none to compare with, so the link says Read the changes again and shows all of them.

Evidence: `rust/mesa-cli/tests/app_pr_merge.rs` (each method and default, one not allowed, no permission and permission unread, what blocks it, a moved head before and during, resolve and reopen) and `app_prs.rs` (`a_row_is_ready_only_for_who_may_merge`), `merge.test.tsx`, `Reviews.test.tsx`, `threads.test.tsx` and `writing.test.tsx` in the app. The shapes of the answers read were checked on public repositories on 2026-12-25. Fakes only for each write: nothing was merged or resolved on a real pull request, and the answers of `twg`'s `merge`, `resolve` and `reopen` come from its 1.6.0 code.

## Amended 2026-12-25: whose words, and a cancelled summary (#1716)

- **Whose words.** `mesa prs show --json` says of each comment whether it is `mine`, by the provider's id and not by a name two people can share. In `conversation` the words of a review have its `verdict`. GitHub ties the two together. Bitbucket ties no comment to an approval or a change request, so Mesa takes the date of each from the pull request's activity (the call it already makes for the commit I last reviewed) and that person's comment nearest to it, within two minutes: `mesa prs finish` sends the verdict and then the words. A participant's `participated_on` was not used: it names one verdict, and for a change request it can be the date of a later comment.
- **What is new, and who checked.** An answer in a thread of mine after my last word is `new`, by the rule that makes the thread `answered`. A comment verdict keeps the `agent` of the session that gave it, as a finding does; one kept before this says "The agent".
- **Cancel the summary.** Write it from my comments has Cancel now, the same way as a question: `mesa prs ask ... --summary --id <name>`, ended by `--cancel <name>`. What I wrote stays, and an answer that came all the same is not put in.
- **The arrows of the bar** go through the threads, the findings to decide on and my drafts. One that answers a thread is in that thread's card, so it is no stop of its own.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (`prs_show_lists_every_*`, `prs_show_says_the_verdict_beside_its_words_on_bitbucket`, `prs_ask_ends_when_it_is_cancelled`), and `threads`, `findings` and `asking` in `apps/desktop/src/features/prs/pullRequest/`. Fakes only: no real pull request was read.

## Amended 2026-12-25: all the changes first, my answer, and the checks (#1718)

The owner tried a next round and did not see that only a part of the changes showed. This changes how #1701 and #1698 opened a pull request; what is compared, and with which commit, is as before.

- **All changes first.** A pull request opens on all its changes. One menu says which ones show and what each choice holds: files, the author's commits, and when the newest was made (`since.pushed` in `mesa prs --json` and `show`, by the commit's own date, as neither provider gives the time of a push in these reads). A next round reads both diffs, one call more than before, for the marks and the counts. Only See what changed, in the list, and See what is new, after a push, open on the new ones.
- **One line.** The lines under the head were up to five. Now one shows over the diff, the first that applies: only the new changes show, answers to my comments I have not gone to, findings to decide on, why the new ones could not be told, a conflict. What it leaves out is said where it belongs: my drafts on Finish review, the findings in the column, a conflict, a draft or an end beside the title, the rest in About. Which answers were gone to is kept while the pull request is open in the app, and is no record.
- **My answer** is beside the title. On GitHub a comment alone is no review and has no verdict, so You commented is read from my last word. Finish review is the quiet Change my answer while that answer stands and I have nothing to send; with commits or replies after it a new answer is due, so it is Finish review again.
- **Checks** are read by number (`mesa prs checks <project> <number>`) in a tab of the column, from the pieces of a Session's Checks panel. A log needs no agent; asking one to fix it does, so that is only in a Session.

Evidence: `changes/nextRound.test.tsx`, `PrScreen.test.tsx` and `side/ChecksPanel.test.tsx` in `apps/desktop/src/features/prs/pullRequest/` (both providers), `Reviews.test.tsx`, `keptReviews.test.tsx`, and `buckets_follow_my_last_word` in `rust/mesa-core`. Fakes only: no real pull request was read.

## Amended 2026-12-25: an answer that leaves something out (#1720)

Read on public Bitbucket repositories with `twg` 1.6.0, read only.

- **No counts.** `diffstat` gives null for the lines of a file Bitbucket does not count, such as a lock file. Mesa keeps null, sums what is known, and gives null for the sum when no file is counted: a zero would say that nothing changed. An advisor cannot weigh such a file against its limit, so a pull request with one is `needs-you`.
- **A batch with one that failed.** `pull-requests get` with several numbers ends with exit 3 when one did not read, and also when only a part of one did not, such as the commits of a deleted fork, with `ok: true` on every item. Mesa reads the items whatever the exit code. The ones that did not read, or have a field Mesa does not know, are named in `missing` (`{project, reason}`, absent when there is none), which is no `problems`. GitHub's list is read node by node in the same way; a null node has no number, so it is counted. A read twg refuses to the account (401, 403) stays a problem of the project.
- **Automations stay strict.** A rule on pull requests knows an event as new because it was not there at the last tick, so one missing pull request, or its comments or checks, would bring its events back as new. There the read fails as before and keeps the baseline; missing commits alone no longer fail it.
- **Words.** What a CLI said is shown as one line of 200 characters at most, and of JSON only the message in it.
- **A log that is gone** is `not_found` with `details` `{reason: "log-gone", url}`, told by the words of `twg` (`HTTP 404: Log in step`) and `gh` (`log not found`, `HTTP 410`), as neither gives a code.

Evidence: `rust/mesa-cli/tests/app_prs.rs` (`*_hides_no_other`, `a_bitbucket_file_with_no_counts_*`, `what_twg_prints_*`), `app_pr_checks.rs` (`a_log_that_is_gone_*`), `app_automations.rs` (`a_bitbucket_read_that_misses_a_part_*`), and `changes.test.tsx`, `Reviews.test.tsx` and `ChecksPanel.test.tsx` in the app. The words of `gh` for a log that is gone are from its code, not from a real one.

## Amended 2026-12-25: the list asks Bitbucket only for what changed (#1723)

Bitbucket answered 429 after a few reads of a repository with 49 open pull requests, as each read asked for every one of them again.

- **What moved.** The one `pull-requests query` gives `updated_on` and `comment_count` of each. A push, an approval or a change request moves the first, a comment or a reply the second. One with neither moved is not read again. What was read is kept per repository in `~/.mesa/<profile>/prs/.bitbucket/<workspace>/<name>.json`, with its title and nobody's other words.
- **What does not move them** (resolve, reopen, a pending draft, the base, builds) is bounded by age: 10 minutes for an open row that shows, an hour for the rest. `mesa prs --fresh`, the app's Refresh, reads the rows that show again whatever their age, and an act in Mesa (draft, edit, discard, keep, finish, publish, resolve, merge) has its pull request read again, also when a read was under way; what was kept serves only a list the limit cuts short. The size is asked again only when the head moved.
- **My own** are not read for the list. Automations and the advisor read everything as before and keep nothing.
- **A 429** has a failure reason of its own, `limited`. The read stops there, also for the profile's other Bitbucket projects, as the limit is the account's; the rows stay as they were kept, and `problems` says "Bitbucket asks Mesa to wait. Try again in a minute."
- **GitHub** stays as it is: its list is one GraphQL call per project.

Counted on a public repository with 50 open pull requests, none of them for me, on 2026-12-25, with `twg` 1.6.0: every read was 3 `twg` calls and 238 Bitbucket requests; now the first is that, and the next is 1 call and 1 request. With all 50 shown (`--all`) the first adds 101 calls and 201 requests, and the next 1 of each, for whether I may merge. `--done` adds 3 calls to every read. Left out of these: `twg --version` and `twg whoami`, twice, at each read, which ask Bitbucket nothing. The size and conflicts of every row that shows are read now, and not of the first 25 alone, as they are asked once.

Left open: the app's timer, every 15 minutes, still reads the open rows that show again, for their checks and conflicts. One that does not show, such as one with a draft left on Bitbucket's own page, can be an hour late, also after Refresh; whether adding a reviewer moves `updated_on` was not checked. No real 429 was provoked: its words are the ones the owner saw, and `twg`'s code.

Evidence: `rust/mesa-cli/tests/app_pr_list.rs` (a fake `twg` that counts its calls) and `Reviews.test.tsx`.

## Amended 2026-12-25: my own are in the list (#1726)

The owner wants to open, from Reviews, the pull requests agents opened in their name. My own open ones are now read for the list, on Bitbucket kept and read again as the others that show (#1723), so a second read with nothing changed is still one query per project. Their `turn` is `mine`, which no count of what waits on me has, and their bucket `other`, so no automation or review round takes them for a review. The app's Yours tab has them, and Everyone, of one project, has what its All open PRs switch showed.

Evidence: `app_pr_list.rs`, `a_github_row_says_whose_turn_it_is_and_why` in `app_prs.rs`, and `Reviews.test.tsx`. Fakes only: no real pull request was read.

## Amended 2026-12-25: agents merge and resolve again (#1725)

The owner wants agents and bots to merge and resolve with Mesa's commands. This replaces "Only a person" of #1715.

- **Who.** A plain session, a bot's session and Claude Code outside Mesa run `mesa prs merge` and `mesa prs resolve` (with `--reopen`), on GitHub and Bitbucket. In a session of a project, `mesa prs merge <number>` is enough.
- **Who not.** A review session, as it reads untrusted pull request text, and an advisor, whose verdict is all it has, are refused before a provider call. Their deny rules stay. A session of another profile than the one the command names is refused too, as Mesa cannot tell there whether it reviews; `mesa prs defaults --review` has the same guard, so it refuses one as well.
- **What stays a person's:** finishing a review, approving, and deciding on findings.
- **The checks are the same for everyone:** who may merge, the allowed methods, the moved head, and the refusal of a conflict, a failing check or a blocking rule until `--yes`.
- **The receipt** of a merge or a resolve has the session that did it as `actor`. Claude Code outside Mesa has no session, so its receipt has none.

Left open: the guard reads the caller's own record. A session that a review session starts, or hands off to, is a plain session (#803), so it may merge and resolve, as it could before #1715. A command run without `MESA_SESSION_ID` reads as one outside Mesa.

Evidence: `rust/mesa-cli/tests/app_pr_merge.rs` (`an_agent_merges_and_resolves`, `a_review_session_and_an_advisor_neither_merge_nor_resolve`, each on both providers). Fakes only: nothing was merged or resolved on a real pull request.

## Amended 2026-12-25: the list and a pull request open fast (#1732)

The owner waited about 30 s for Reviews and 6 s for a pull request. Nearly all of it was calls to `twg` that waited for each other: one project after the other, each asking who I am first, and seven calls for one pull request in six steps.

- **Once per command.** Who I am on Bitbucket, whether a CLI is ready and where I may write (one look per workspace) are asked once, by whichever project needs them first (`prs/reach/asked.rs`). A read that went well says the CLI is ready, so its version and sign-in are looked at only when one fails. Who I am is never kept between two commands: a sign-in as someone else counts at the next one, and lets go of what was kept for the other account.
- **Side by side, with a limit.** 8 projects at a time, and never more than 8 `twg` at once in a process, as each start costs half a second of a processor. The number of requests is lower than before, not higher. A 429 in one project stops the others before their next step.
- **One pull request** is two steps: who I am, itself and its files; then its conflicts, activity, merge checks and target branch.
- **The closed ones** are asked for again only when one left the open ones, at Refresh, or after an hour. Before, their three queries for each project ran at every read. One opened and closed between two reads can be an hour late in Done.
- **Whether I may merge** is kept for 10 minutes, as the rows that show are, and asked again by Refresh.
- **The last answer shows first.** `mesa prs --done` keeps each project's part as soon as it is read (`prs/.list.json`), and `mesa prs show` the page of an open pull request (`prs/<project>/<number>.page.json`, both 0600, a page for 14 days). `--kept` gives them at once and asks nobody. The app shows them while it reads, says so, and holds the rows still while the pointer is over them.
- **What is kept is only shown.** Merge and Finish review wait on the screen until the pull request was read again, and `mesa prs merge`, `finish` and `resolve` read it from the provider first, as before.

A project that does not read leaves its part of the last list as it was. After a sign-in as someone else, the last list and page show, as the other account's, until the new ones are read. A pull request that does not read shows why, not its kept page. Opened for the first time, it shows its row's facts until the whole page is read, as the screen draws comments, checks and changes together.

A kept page has other people's words, which the kept Bitbucket facts (#1723) do not: it is the page the person opened, in their own profile.

Evidence: `rust/mesa-cli/tests/app_pr_fast.rs` (fakes that take a set time and log when each call begins and ends), `Reviews.test.tsx` and `PrScreen.test.tsx`. With 14 Bitbucket and 4 GitHub projects, 12 pull requests and fakes that take 0.8 s: `mesa prs` from 33.4 s to 2.5 s, `mesa prs --done` again from 34.4 s to 2.6 s (the first time from 43.8 s to 10.1 s), `mesa prs show` from 5.0 s to 1.7 s, and either with `--kept` 0.02 s. What holds the first `--done` is its four queries for each Bitbucket project, as `twg` takes one state at a time. On real projects (15 pull requests), only read, before the closed ones were kept: `mesa prs` from 33.5 s to about 3.3 s, `mesa prs --done` from 30.5 s to 9.9 s, a Bitbucket pull request from 6.4 s to about 3.2 s, and one on GitHub as before, under 1.1 s.

## Amended 2026-12-25: the list names the session behind a pull request (#1742)

The owner's review bot left findings from its own chat, and Reviews said "3 findings to decide on" with no name and nothing to open.

- **Core decides, in one place** (`prs/sessions.rs`), for `mesa prs` and `mesa prs show`: `sessions`, newest first, each with its id, name, agent, bot, and `as`, what it is to the pull request. One I review has its review sessions, the newest round first, then the sessions that left the findings still to decide on. One of mine has the sessions on its branch in that project, and none when that branch is main or master, as every session in the project's own folder is on it. Another default branch is not looked up: that is a git call for each project at each read, for a pull request from it, which is rare. A session on the branch through an additional project counts there too.
- **From Mesa's records alone**, at each answer, also for `--kept`: no request to GitHub or Bitbucket, and nothing of it is kept with the list.
- **No state of a session that runs.** The app takes it from the board. Only one that ended has its last state (`ended`), as the board leaves it out a day later.
- **A finding keeps the name and bot of its session**, so one whose session was removed still says who left it (`gone`), with nothing to open. One from before this has the agent alone. Claude Code outside Mesa has no session and is not named.
- **"Is reading the changes" is said of a review session only.** A bot at work in its Home chat may be at anything.
- **A round the person starts after a bot's is the person's.** It no longer reports to the bot's round, so it does not carry the bot's name.
- **A session that left the board opens too**: archived, or over for a day. The Sessions screen reads its record when the board has none.
- A review that starts after the list was read is added by the app from the board, until the next read.

Evidence: `app_pr_sessions.rs` (GitHub), `the_sessions_behind_them_ask_bitbucket_nothing` in `app_pr_list.rs`, the core test in `prs/sessions.rs`, `Reviews.test.tsx` and `PrScreen.test.tsx`. Fakes only.

## Amended 2026-12-30: any agent, and the context a question needs (#1912)

- **Which agent.** `mesa prs ask --agent <name>` asks another agent than the project's, and the app keeps the person's pick on this Mac.
- **Antigravity can be asked.** It runs in a private folder with a `PreInvocation` hook that hands it the question and denies every tool, the guard `mesa logs ask` has (ADR-0033, `agents/antigravity/guarded.rs`). The hook empties the question's file as it hands it over, so a file still full means the hook did not load, and Mesa refuses the answer.
- **What it is given.** The file's first 60,000 characters and the whole patch of the file are gone. It gets the block the lines are in as the indentation tells it, the hunks nearest the lines first within 12,000 characters, the description, and what `git grep` finds in the project's checkout at the pull request's head, else at the base: definitions of the names on the lines, those they name in turn, and the uses of what the lines define. Files that hold keys are never read. The agent still has no tools.
- **Follow-ups.** `--follow-up` reads the earlier turns on stdin. Nothing is kept by Mesa but in the app's own card.

Evidence: on 2026-12-30 four questions were put to Claude about lines of #1899 and #1906, before and after. Before, three of the four answers ended in what could not be told from the text given, as a definition or a caller was missing. After, all four answered the question from the code quoted. The prompts were 8,800 to 16,400 characters before and 9,200 to 11,700 after. Codex 0.179 and Antigravity CLI 1.6.6 answered one of them for real; Antigravity's web search was denied by the hook. Fakes: `rust/mesa-cli/tests/app_prs.rs` (`prs_ask_*`) and `asking.test.tsx`.
