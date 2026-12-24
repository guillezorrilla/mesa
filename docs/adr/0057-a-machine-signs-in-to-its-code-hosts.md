# ADR-0057: A machine has a sign-in of its own to GitHub and Bitbucket, and plain git uses it

Status: accepted, amends ADR-0050 (what is signed in to from the Mac), amended 2026-12-24
Date: 2026-12-24

## Context

A copy (ADR-0051) brings projects and no sign-in, so on the machine `git pull` of a private project fails, and so do pull requests, until the person sets both up in a terminal. #1671 asks for one page that does it, for the hosts the projects there use.

## Decision

- **The sign-in is the machine's own.** Nothing of the Mac's sign-ins, SSH keys or Keychain is read or sent. The host's own program signs in there, `gh` for GitHub and `twg` for Bitbucket, as an agent does (ADR-0050): the Mac opens the page, after it checked that it is a page of that host's sign-in, each page once. Links, commands to run and the token's scopes are the Mac's own, whatever the machine says.
- **Git works as in any terminal.** Mesa writes a file of its own for each host, `~/.mesa/git/<host>.gitconfig`, and one line in `~/.gitconfig` that includes it. It has the helper that answers git for that host over https, by its whole path, and the rules that send an SSH address of that host over https. So every shell there works, with either kind of remote, and no project's remote is written. `gh auth setup-git` is not used, as it replaces a helper that is there.
- **What the machine had stays.** Its lines come first and git takes the first of two equal ones. A helper it has for that host stays the only one, a `gh` that is signed in is used as it is, and a program that is there is not replaced. Signing out takes the line and the file away, and signs the program out only when Mesa signed it in.
- **Bitbucket needs a login and a token.** `twg login` covers Jira and Confluence as well, which the page says. It gives nothing for git, and nothing for Bitbucket's pull requests: twg asks for an API token for these, and only once it is logged in. So the login comes first, and the token, which the person makes once on Atlassian's page with the scopes the page names, is the second step of the same row. It is tried with a read before it is kept.
- **The token is given to git for `https://bitbucket.org` alone**, by `mesa code credential`, from `~/.mesa/secrets/` (ADR-0049). It crosses on stdin, to twg's own setup too, and is in no argument, log, record or error.
- **A missing program is its maker's own file**, put in `~/.local/bin` without `sudo` after its SHA-256 is the one its maker publishes. Atlassian's terms are agreed to by the person first, before anything is downloaded.
- **Each project is tried with a read alone**, `git ls-remote`, which asks nothing and ends after 15 seconds. One git does not get to is named with why. A push is not tried, and not claimed.
- **What Mesa cannot do it names**: a host with no sign-in here, and a name of the Mac's SSH config, which may be a second account of a host. Neither is guessed.

## Considered

- **Copying the Mac's sign-in or key**: it opens everything the Mac can, on a computer others may reach, and taking it back takes the Mac's away too.
- **An SSH key made on the machine**: it does git and no pull requests, so Bitbucket would need the token as well.
- **The hosts' `setup` commands and installers**: gh's replaces helpers, and Atlassian's writes in the person's shell files.
- **Rewriting the remotes**: the projects would differ from the ones on the Mac.

## Consequences

- Whoever can sign in to the machine as its user can use these accounts from there. The page says so and links where each host takes the access back.
- A Bitbucket token ends after a year at most. Atlassian does not say when through its API, so the page cannot warn before: the check names it once it has ended, and only the token is asked for again.
- A machine that was logged in to twg before keeps that login when Mesa signs out, and twg keeps the Bitbucket token beside it, as it can take back only both. The token is taken back at Atlassian, where the page links.
- `gh` and `twg` are on the PATH of a login shell, of Mesa's terminals and of its sessions, as the agents are. `ssh <machine> gh` reads no profile and needs the whole path; plain git does not.
- A host with several accounts has one here. A project of another needs a key of its own there, by hand.
- When a program changes what it prints, or the address of its page, the sign-in fails with the command to run by hand, until `rust/mesa-core/src/code/` is updated.

## Evidence

On 2026-12-24, in throwaway containers (Ubuntu 24.04) up to each host's code, with no account signed in: gh 2.108.0 and twg 1.6.2 print the pages and codes read here, both makers' sums matched their files, and `twg setup bitbucket` does nothing before a login. `rust/mesa-cli/tests/app_code.rs` and `app_code_sign_in.rs` commit, push and pull with plain git from a login shell and one that is not, for both hosts and both kinds of remotes, over stand-ins.

The same day, over real SSH between two local containers with invented accounts: up to each host's code with the real `gh` and `twg`, which Mesa installed there, and a read of a public repository. Then, with stand-ins for the two programs and a local git server over https under both hosts' names: a wrong token refused and the right one kept, a commit, a push and a pull or fetch from a login shell and one that is not, a commit and push from tmux, all four remotes left as they were, no answer for another host or over http, no token on the Mac's side, and nothing of Mesa's left in git after signing out. A real sign-in has not been done.

## Amended 2026-12-24: every address, two GitHub accounts, one step for Bitbucket (#1681)

**Every address.** `FORGES` in `git/remote.rs` is the one list of the names each host's SSH answers on, and git's rules are made from it, so an address that Mesa reads as a host's is one that git on the machine gets to. A name of the Mac's SSH config is known by the host it leads to: when a project's address has a name the machine does not know, the Mac asks its own `ssh -G`, and sends that name and its host, only for GitHub and Bitbucket. No key, path or other line of the config goes. A name that the machine's own SSH knows is left to it.

**An account for each project.** GitHub can be signed in to with more than one account. Which one a repository uses is kept in Mesa's git file on the machine, as `mesa.<owner>/<name>.account`, which git skips:

- It is the one that can read it, found by a read alone. When more than one can, it is the one the address points to: the name in it, the account that other projects of the same SSH name use, or the owner itself. Else the person chooses, with `mesa code use` or on the page, and the choice is tried first.
- Git asks `mesa code credential` with the repository's path (`useHttpPath`). It asks `gh auth token --user` at each use and answers that one git. A repository with nothing kept, as a new clone, a submodule or LFS, is found the same way, in ten seconds for all of it. A name that only the address gives is used and not kept, as anyone may have written a submodule's. When no account can read it, the answer is `quit`, so git ends and asks nobody.
- Mesa's own calls to `gh` get the token in `GH_TOKEN`, for that one run. When it cannot be had they fail; they never use another account.
- With one account, `gh` answers as before, and nothing is kept.
- Where the machine has a helper of its own for GitHub, that one stays, and Mesa answers only for the repositories that another account alone can read.

**gh's active account is never switched**, but for one moment: `gh auth login` makes the new account the active one, so Mesa puts the earlier one back at once. What was active is written down first, so when Mesa ends in between, its next look does it, unless the person switched since.

**What gh cannot do.** It has no account by folder. `gh` typed on the machine uses its active account in every project, and the page says so, with what to put before a command for another one.

**Bitbucket in one step.** `twg` takes an email and an API token from its environment (`TWG_BBC_USER`, `TWG_BBC_TOKEN`) with no Atlassian login, which "Bitbucket needs a login and a token" above did not know. So the token and its email are all that git and Mesa's pull requests need. Both are tried before they are kept, each permission that a read can show too, and one that is missing is named. The email is in Mesa's git file, the token in `~/.mesa/secrets/` as before, and twg gets both for its one run. Who the person is comes from their membership of the workspace, which is what `read:workspace:bitbucket` is for. The Atlassian login is an extra: it adds Jira and Confluence, and gives twg the token as its own, so that twg typed by a person or an agent works too. A machine that has both from before goes on as it is.

**A machine signed in before** gets the new rules when its Mesa starts to serve, or at the next look. No sign-in is asked.

Considered: copying the Mac's keys or forwarding its SSH agent, which opens the Mac's accounts to whoever is on the machine; `gh auth switch` before each use, which changes the account under every other program there; a `GH_TOKEN` in every session, which gives all of them one account's token; and a Bitbucket client of Mesa's own. One account for each project, and its token asked by name for one child, is how [orca](https://github.com/stablyai/orca) does it too; no code of it is here.

Consequences: "A host with several accounts has one here" no longer holds for GitHub. Bitbucket has one. A token's permission to write shows only when something is written. A repository that anyone may read is one that every account can read, so it waits for a choice unless its address points to one. An account signed out by hand is forgotten at the next use, and its repositories find another. With a helper of the machine's own, a new clone that only another account reads fails until Mesa looks at it as a project. Git's rules go by the very letters of an address, so one that writes the host in capitals works from Mesa's first look at it. When Mesa ended in the middle of adding an account, a login the person makes by hand before Mesa's next look cannot be told from that one, and the earlier account is put back. A person who is no member of a Bitbucket workspace needs the Atlassian login for Mesa to know which pull requests are theirs.

Evidence: `app_code_accounts.rs` and `app_code_sign_in.rs` over stand-ins for GitHub, Bitbucket, `gh` and `twg`. gh 2.108.0's source for the login, the token by name and its git helper. twg 1.6.2 in a container against a stand-in for Bitbucket's API, with an invented token and no login: it lists and reads pull requests, makes a pending comment, and answers 403 for a missing permission. And over real SSH between two local containers, with a git server under the hosts' names, real git, and stand-ins for signing in: both accounts, a name of the Mac's SSH config, ports and capitals, a choice, a wrong token and one without a permission, pushes from three kinds of shell, new clones, and signing out of one and of all, with the remotes left as they were and nothing secret on the Mac's side. The real gh found the repository in a folder whose remote has the Mac's name. A real sign-in has not been done.
