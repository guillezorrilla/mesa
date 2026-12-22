# ADR-0046: A person signs in at their company's own provider, and the Mac checks the token

Status: accepted
Date: 2026-12-22

## Context

A company wants to require that whoever starts agents with Mesa is one of its people (#1516, epic #1378). Mesa has no accounts and no server for it, and gets neither. [docs/spikes/company-sign-in.md](../spikes/company-sign-in.md) proved the flow with a real Google account, ran 62 cases against a fake provider and lists what is untested. On 2026-12-22 Mesa's own code passed with real Google accounts, on a debug build with a test client: nothing started before a sign-in, a work account was accepted, Google renewed the sign-in, sign-out left nobody, and a personal account was refused (`no_company`).

**It does not stop a person who controls the Mac.** All of it runs on their Mac, as them. It is a rule for people who keep to it, and proof of who signed in on an honest Mac.

## Decision

**The flow**

- The authorization code flow with PKCE (S256), `state` and `nonce`, in the default browser, back to a listener on 127.0.0.1 that takes one `GET /callback` to its own address. One OpenID Connect path, with presets for Google and Microsoft; any other provider by issuer and client id in the managed config, which the check refuses for Google's and Microsoft's own addresses: their issuers name no company.
- Mesa asks for `openid email profile`. Microsoft and other providers give a refresh token only for `offline_access`, so they are asked for that too; it lets Mesa renew the sign-in and read nothing more. An answer that grants anything else is refused, and so is one without a refresh token, as it could never be checked again.
- Requests to the provider ignore `~/.curlrc` and the environment, follow no redirect and speak https alone. A Mac that reaches the internet only through a proxy named there cannot sign in.

**What is checked**

- The ID token counts only after, in this order: RS256 by Mesa's choice, a signature by a key the provider publishes now, `iss`, the company, `aud`, `azp` when present, `exp`, `iat`, `nonce`, and the company being on the managed list. For Microsoft the signing key's issuer too. The Mac's clock has to be within 5 minutes of the provider's `Date`.
- The company is `hd` at Google, `tid` at Microsoft and the issuer elsewhere. The person is `iss` with `sub`, and at Microsoft the tenant with `oid`. Never the email address, which a company can give to someone else.
- A managed config that names Google or Microsoft without `signIn.companies` is invalid: with no list, anyone's company would do.

**What is kept, and where**

- One item in the login Keychain, service `mesa.sign-in`, for every profile: the refresh token, the person, the client, and the times of the last check and the latest clock seen. The access token is dropped. While the browser is open, `~/.mesa/sign-in.json` (0600) holds the address to copy, and no token or code verifier.
- A record is stamped with `<issuer>#<id>` for the person, over `org.person`. The Audit log's `signin.in` event has the email address once, so a company can tell whose id it is.

**While locked**

- Nothing starts, resumes, forks, queues or is sent through Mesa: `sign_in_required`, from the app, the CLI, `mesa serve`, automations and bots. Starting an agent and sending a prompt each ask for themselves (`signin::allows`), so a hook or a new command that does either is refused too. The gate asks before a command writes anything, and alone for `answer`, `type` and `keys`, which only a command reaches. A queued session stays queued, child reports and PR events stay pending, and an automation's last missed time runs once somebody signs in.
- Sessions that run keep running, and can be watched, stopped, and answered in their own terminal. Answering through Mesa is sending, and so is changing a model or a mode, so both are refused; a Structured session, which has no terminal, waits.
- Reading an agent's plan limits starts that agent, so those readings pause too.
- A managed config that is there and cannot be read locks Mesa, though a person can still sign out, and so does a Keychain that does not answer. With no managed config nothing is asked, and nothing changes.

**How long it holds**

- Each hour while Mesa is used, or its scheduler is installed, the refresh token gets a new ID token, which has to pass every check again and name the same person.
- `invalid_grant`, `admin_policy_enforced`, no company, a company not listed or another person ends the sign-in at once and deletes it. Any other failure lets the grace time run, so a mistake at Mesa's own client locks nobody at once.
- The grace time is 72 hours from the last check, 1 to 720 by the managed config. It is counted by the Mac's clock and by one nobody can set, which runs from the Mac's start and through sleep. A clock moved back behind the latest time seen locks until it is right.

**Mesa's own client**

- Google wants a client secret from a desktop app too, and says it is not treated as one. The release workflow puts the client into the build of `mesa`, from the `release` environment, which deploys from `v*` tags alone after the owner's approval. The repository holds none, `pnpm check:client-secret` fails CI on one, and `build.sh` stops if the compile prints it. A build from source has no client and says so.
- The secret is treated as known to everyone: anyone can read it out of a release. No check depends on it.
- This departs from ADR-0014, where the Broker holds each secret: it would then see every company's tokens.
- A company may bring its own client, id and secret, in the managed config.

## Consequences

- A person who controls the Mac can run a Mesa with the check taken out, run Claude Code or Codex without Mesa, put an older sign-in back in the Keychain, take the refresh token elsewhere, or, as its administrator, trust a certificate of their own or change the managed config. What must hold against them is checked elsewhere: at the provider, the model's account, the repository. A company-only share is protected by the company's key, not by this.
- It does not stop another program of the same person from reading Mesa's data, someone at an unlocked Mac, a disabled account while the Mac stays offline within the grace time, or a session that already runs.
- Microsoft and other providers say "(untested)" wherever they are named until a real sign-in is recorded in the spike. A company that offers only SAML is not covered.
- Mesa has to keep a home page and a privacy policy on a domain of its own for Google.
- A changed Google secret stops the renewals of every older Mesa: people go on for the grace time, then have to update. [docs/release.md](../release.md) has the order that avoids it, and what to do if Google suspends the client.

## Not chosen

- The Broker holding the secret, for the reason above.
- The email address as the company or the person.
- Trusting TLS in place of the token's signature, which OpenID Connect allows.
- A JWT crate: `ring` checks the signature, and the checks that matter most would still be Mesa's to write.
- Locking what runs. It would lose work, and a session's agent needs no Mesa to go on.
