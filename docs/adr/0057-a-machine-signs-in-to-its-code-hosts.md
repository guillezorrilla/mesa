# ADR-0057: A machine has a sign-in of its own to GitHub and Bitbucket, and plain git uses it

Status: accepted, amends ADR-0050 (what is signed in to from the Mac)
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
