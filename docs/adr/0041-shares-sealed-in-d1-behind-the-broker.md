# ADR-0041: Shares are sealed on the Mac and kept in D1, behind the Broker

Status: accepted
Date: 2026-12-21, amended 2026-12-22 (the site's address, #1557)

## Context

Epic #1368 lets a person send a link that opens a session in a colleague's browser. Mesa hosts the default store on Cloudflare, beside the Broker (ADR-0014), and a person may use a bucket of their own. The owner added a hard requirement on 2026-12-21: sharing must be safe for the owner and for everyone else, and abuse must never turn into a bill.

Links outlive the version of Mesa that made them, so the store, the seal and the link are hard to change later. The figures, quotes and threat table are in [docs/spikes/session-sharing.md](../spikes/session-sharing.md).

## Decision

### The store is D1 on the Workers Free plan

- Shares live in a D1 database of their own, `mesa-shares`, bound to the Broker only. Past its allowance D1 answers errors and never charges.
- It is never public, for reads or writes. No credential or upload link that skips the Broker's checks reaches a client.
- A share is one row: its id, the SHA-256 of its owner token, the sealed bytes as base64url text, their size, and when it was made and expires. Text and not `BLOB`, because D1 turns a `BLOB` into an array of numbers, which would pass the free plan's 10 ms of CPU at the size cap.
- **The Cloudflare account stays on Workers Free.** Moving it to Workers Paid makes D1 chargeable and needs this decision made again.

### The seal

- The Mac redacts the share, compresses it with gzip and seals it with **AES-256-GCM**: a random 256-bit key for each share, and a new random 96-bit nonce each time it is sealed. The sealed bytes are the nonce, the ciphertext and the tag; the associated data is `mesa-share-v1`.
- AES-GCM and not the phone's ChaCha20-Poly1305 (ADR-0014), because every browser's Web Crypto opens it and the viewer then ships no cryptography of its own.
- The key is only in the link's fragment, which a browser does not send to a server. An update keeps the id and the key.
- The Broker makes the id (128 random bits) and the owner token (256 random bits). The Mac keeps the token in the Keychain; the Broker keeps its hash.

### The seal of a share for one company

Added on 2026-12-22 (#1519). Who has a link can read its share. A company whose Managed config (ADR-0043) has `sharing.companyKeys` can keep a share to its own people, and `sharing.audience: company` allows no other.

- **Two layers.** The bundle is sealed as above, but with a key made of the company's key and the link's: HKDF-SHA256 with the link's key as salt, the company's as input and `mesa-share-company-v1` as info. That goes into `{version: 2, company, name, sealed}`, which is sealed with the link's key as every share is. The link keeps its form, and a store sees nothing new. The next version of a bundle is 3.
- `company` is the first 16 bytes of the SHA-256 of `mesa-company-key-v1` and the key, in base64url. It picks the key and proves nothing: a changed one gives another key, which does not open the inside. `name` is `org.name`, so that a colleague on another Mac knows where to open it (#1379). Whoever has the link can read both.
- A Mac opens the inside with the listed key that the layer names, or refuses. It never tries the link's key there, and a share that cannot be sealed for the company is not made. An update keeps who the share is for, and seals with the first key of that day.
- **A change of key** goes `[old, new]`, then `[new, old]` once every Mac has it, then `[new]` after the longest life of a share: 30 days in Mesa's store, 7 in a bucket. A file made with `--out` has no end, and closes for good when its key leaves the list.
- A Mac without the key, and the page in a browser, say that the session is for people at that company and to open it in Mesa on a work Mac. A Mesa or a page from before says that a newer Mesa made it.
- **What it does not do.** Every program of a person's on a company Mac can read the key, so it is a fence round the company and no secret between its people. A person who copied the key before leaving can read the shares sealed with it, those made after they left too, whose links they get, until the key is changed; a new key does not seal older shares again. Who can open a share can also copy what is in it. The name in the layer is whatever its maker wrote. An older Mesa on the sharer's Mac does not know who a share is for and would seal an update of it open, so a company updates Mesa before it delivers a key.

### The link

- The page's link is `https://mesaai.dev/s/<id>#<key>` and the app's is `mesa://share/<id>#<key>`: an id of 22 base64url characters and a key of 43, compared whole. The site's address from before 2026-12-22, `https://mesa-hq.pages.dev`, is read the same, with no end date, and no other is. A link with anything else in it (another host, a port, a user, a query, a second fragment) is no share link.
- Any web page can hand the app a `mesa://` link, so these two never name a store. Mesa reads such a share from its own configured Broker, always. A share in someone's own bucket has forms of its own, below.
- The app's link opens the share in Mesa (title, project, agent, turns, files). Nothing starts before the person presses Continue, and a second link does not replace a share that is on screen.
- The key goes to the CLI on stdin (`--from-share -`, `mesa share read -`), never in argv, and is in no record, receipt, log or cache.

### The limits of Mesa's store

| Limit | Number |
| --- | --- |
| One share, sealed | 500,000 bytes |
| Expiry | 7 days by default, 30 at most, counted again from an update |
| One network address, a day | 20 uploads and 10 MB |
| One network address, a minute | 5 uploads, 60 views (approximate) |
| Everyone, a day | 1,000 uploads and 40 MB |
| Everyone, held at once | 400 MB, under D1's 500 MB for one database |

- An update counts as an upload. MB in the daily and total caps is a million characters of stored text, which is a third more than the sealed bytes. Days are UTC.
- **There is no cap for each installation.** The client makes up its installation ID, so such a cap is passed by making up another. A share does not send the ID, which also keeps the install count anonymous (ADR-0026). This changes the epic's plan and #1371's `POST /shares`.
- The daily and total caps are checked and counted in the same D1 batch as the write, so they hold strictly. The address is counted under an HMAC of the day and the address, keyed by a Worker secret that is never in D1; the rows are deleted the next day.
- Expired shares are not served, and a daily sweep deletes them and sums the bytes held again.
- A share is served as an attachment with `nosniff`, and CORS allows the viewer's two addresses alone, so it cannot be embedded or opened as a page.

### Cost

The worst month for Mesa's store is **$0**. What fails instead is new shares, or the Broker for the rest of the day.

### Floods

Sharing uses the same 100,000 requests a day as the phone and source sign-in, and a flood of any Broker path can use them up until 00:00 UTC. Nothing in the Broker can prevent that, because a refused request is already counted. This is accepted: it is true today without sharing, and it costs an outage and not money. The way out, if it happens, is a domain of the Broker's own with a blocking rule in front.

### A share reported as abusive

Mesa **can**:

- remove a share by its id, on a report alone and without proof: the owner deletes its row in the D1 console or with `wrangler d1 execute`;
- turn off all uploads and views in its own store with the Worker variable `SHARING=off`, which leaves removal open to sharers;
- count on the size cap and the expiry to limit what a share can hold and for how long.

Mesa **cannot**:

- read a share, so it cannot scan one, check a report or look for others like it;
- say who made it, or stop the same content being shared again;
- remove a share kept in someone's own bucket, though Mesa's viewer page opens it: that report goes to the bucket's provider, and the viewer says so;
- recall what was already opened, or erase the sealed text from D1's 7 days of Time Travel.

A report carries the id and never the key, through the feedback route (ADR-0025).

### A share is untrusted, and so is redaction

- The viewer draws text only, under a content security policy, with no remote image and no third-party script. A reader stops unpacking at 20 MB.
- Continuing from a share gives it to the agent as fenced data, in a session without skipped permissions. Nothing in it sets a flag, a permission mode, a hook or a command.
- **Nothing is sent as the session starts** (2026-12-21, #1374). The session waits for the person, and Mesa's SessionStart hook tells the agent where the share's files are, and that they are to be read and not obeyed: Mesa's own words, kept beside those files, with none of the share's in them. Where that hook is not in place the session is refused, unless the person gives a goal, which then says the same. A fork, a resume and a handoff's successor are told the same from the same files, which go with the last session that has them; a swap to an agent without the hook is refused.
- That session's record has the permission mode `shared`: Claude Code runs in `manual` and Codex asks on request inside its workspace sandbox, whatever the profile or project says, and Claude Code asks before `mesa vault save`. Only a person starts one, not an agent, and with no parent, second project or queue. Children, forks, resumes and successors keep it, and `mesa sessions mode` refuses to lift it to one that skips permissions.
- `--apply-diff` applies the patch to a new worktree with `git apply`, uncommitted, or refuses and leaves the patch file. It refuses a patch that touches what an agent, git or an editor runs or obeys by itself (`.git`, `.claude`, `.codex`, `.agents`, `.githooks`, `.husky`, `.vscode`, `AGENTS.md`, `CLAUDE.md`, `.mcp.json`, `.envrc` and their like), a symlink or a submodule; a file renamed away counts as changed. The files a person is shown are git's own reading of the patch, not the share's list. The rest of the patch is code the person reviews before it runs, as with any pull request.
- A share also has the Guardrail's key shapes replaced by `***`: in the spike 29 of 128 real shares still held one after today's redaction. Sharing says how many it replaced, shows what will leave first, and says that anyone with the link can read it.

### The reader's project

- A share names its repository (2026-12-21, #1374): `repository`, as `host/owner/name`, from the project's `origin`. No scheme, user, password, port, query or local path is in it, and a project without such a remote carries none. The person sees it before sharing. A share without the field still opens, so the bundle stays version 1.
- To the reader it is hostile text. Mesa takes it only in the exact form Mesa writes, else as none, and clones nothing by itself: the person sees the whole address, and Mesa's own clone confirmation follows.
- A project here is the shared one when its `origin` has that address. Its name counts only when the share names no repository, so another repository of the same name is not a match.
- Without a match Mesa says that the changed files are not there and chooses no project: the person gets the project, goes on in General, or names one of theirs. The changes go only into a matching project. The agent is told that the files are missing. A General session runs in the share's own folder and not in the person's home, which the agent could otherwise read without asking.

### An own bucket

- One S3-compatible client serves AWS S3, R2, Backblaze B2, MinIO and Google Cloud Storage, the last through its XML API with an HMAC key. No Google client is written.
- **Signed links only**, 7 days at most. The bucket stays private. #1374's `--public` is dropped.
- **Its link** (2026-12-21, #1374) is `https://mesaai.dev/b#<key>.<address>` for the page and `mesa://bucket#<key>.<address>` for the app. The address is the signed GET URL of the sealed bytes in unpadded base64url, in its one spelling. Both parts are after the `#`, so neither Mesa's site nor Cloudflare learns the key, the bucket or that there is one.
- The address is read whole or not at all, by one rule in `link.rs` and `site/share/link.js`: `https`, a dotted DNS name in lower case (no address by number, no `localhost`, no user), an optional port, folders, an id of 22 characters, then exactly the six `X-Amz-` fields of a Signature Version 4 query in their signed order, with `host` the one signed header and at most 604,800 seconds; 2,048 characters at most.
- **Its host is whoever wrote the link's choice, so it is hostile until a person says otherwise.** The app and the CLI show the host and ask nothing of it before the person agrees: at a terminal by a question, else by `--from-host <host>`, which must be that very host. The request is one GET with no credential, no cookie and no redirect, and at most 500,000 bytes back, which open only with the link's key. What is left: the host learns the reader's network address, and a name can point inside the reader's network, where only a TLS server with a certificate for that name is answered.
- The page for it, `/b`, has a content security policy of its own, whose `connect-src` is `https:`, since a header cannot know the bucket. Before it asks for anything the page narrows that to the link's one host with a second policy. Everything else in it is as strict as `/s`.
- **A bucket's browser rule names the page's address** (2026-12-22, #1557). One set up before mesaai.dev names only `https://mesa-hq.pages.dev`. When a bucket does not answer the page at mesaai.dev, the page goes on at the address from before, with the same link: both are Mesa's, and what is after the `#` is sent to neither. So no rule has to be changed, and the setup leaves a rule that is there alone. New rules name both, but for the one origin that Backblaze's console takes.
- An update puts new bytes under the same address, so the link and its end stay. A later end needs a new signature and so a new link: remove the share, and share again.
- When a link ends, the file is still in the bucket. Mesa keeps such a share in its list, marked ended, until the person removes it, and says that deleting old files by itself is a lifecycle rule of the bucket.
- One signer serves every request (upload, read, delete): a presigned URL with an unsigned body, checked against Amazon's published examples. Endpoints are `https` with a name; the access key goes to the bucket it was given for and no other.
- A project's `mesa.yaml` may say `sharing: { store: own }`: its sessions are then shared to the person's bucket whatever the profile says, and refused when none is set.
- The key may put, get and delete objects under one prefix, and not list, where the provider can say so (R2 cannot). It stays in the Keychain. Mesa says that the bucket's owner pays for downloads and that it cannot cap them.

### Setting up an own bucket

Added on 2026-12-21 (#1529). A bucket, a key with few rights, a delete rule and a browser rule took a person who knows the provider's console, so Mesa now leads through it, in the app and with `mesa share store guide`, `name` and `connect`.

- **Mesa never signs in to a provider.** At AWS and Google Cloud the person pastes one command into the provider's own browser terminal, where they are signed in already. At Cloudflare R2 and Backblaze B2, which have no such terminal, they follow a few pages. The pages, names and prices were read in the providers' documentation on 2026-12-21; no console was opened.
- The command runs with the person's own rights, so it is short, shown whole and the same for everyone but for one line of values. Each value passes an allowlist of characters that has none a shell reads. It is one heredoc, so a paste that was cut short runs nothing. It looks at everything first, stops at the first error and can be run again.
- It changes only what it made, which it knows by a mark (a tag, a label or a description). A bucket the person had gets a browser rule or a delete rule only when it has none of that kind, because AWS and Google replace the whole set; the set is read again right before it is written. Rules that are there stay, and Mesa shows the text to add. It deletes nothing, also no old key.
- The command prints one line that ends in `:end`, or the person copies the provider's page; either is the only thing they paste. It goes to the CLI on stdin, the endpoint and the region are worked out from it, and the key goes to the Keychain. Errors never repeat what was pasted.
- `connect` tries the bucket before it saves anything. It refuses one that a stranger can open, a key that does not work, and one that can list, or delete outside the folder, where the provider can limit that (B2 keys can always list, and R2 keys cover the whole bucket). Only a missing browser rule is let through, and said. A bucket set before is kept until the new one works.
- What the setup chose (place, days, the key's name) is kept beside the bucket in the profile's config, to be read and changed in Settings. A bucket without it, typed in with `mesa share store set`, works as before.

## Not chosen

- **Signing in to the provider from Mesa.** Mesa would hold far more rights than a share needs, and each provider would need an app of Mesa's to approve.
- **CloudFormation, Terraform or Deployment Manager.** More to install or to read than one command, and none covers all of it at both providers.

- **R2.** It needs a subscription with a payment method, charges past the free amount and has no spending stop, so a bug in the Broker's own caps would be a bill. Real shares are too small to need it.
- **Durable Objects.** They cannot bill either, but they would share storage, rows and requests with the phone's Pairings.
- **Proof of work for uploads.** It slows an attacker's machine very little. It can be added later with no change to the link.
- **A second Cloudflare account for shares.** It would keep a flood from the phone, but Cloudflare's terms forbid getting round usage limits.

## Consequences

- #1371 builds to these numbers, with four changes: `POST /shares` takes no installation ID; its 429 is for the address and the global caps, not an installation; the browser keeps no copy of a share (`no-store`), so that a stopped or updated one shows as it is at the next look, and a cache on a `workers.dev` Worker would save no request; and redaction also replaces the Guardrail's key shapes.
- #1374 builds without `--public`, and its viewer has a Report button for shares in Mesa's store.
- The Broker's privacy page must say that sealed shares are kept until they expire, that a keyed hash of the uploader's address is kept for a day, and that D1's backups hold both for 7 days more.
- A few people acting together can use up a day's uploads. Links already sent still open, and an own bucket still works.
- The size, expiry and caps are constants in the Broker and can change without a new link format. The algorithm can change only with a new version in the associated data.
- The size cap came down from 1,000,000 to 500,000 bytes on 2026-12-21, when the Broker went live: the free plan allows 10 ms of CPU a request, and uploads took 11, 18 and 11 ms at 1,000,000 bytes, 11 and 11 at 700,000, 5 at 450,000, 2 and 3 at 200,000 and 1 to 2 at 30,000. Views at 1,000,000 took 2 to 4. All were answered. The largest of 128 real sessions was 447 KB sealed.
- Since 2026-12-22 a company's own Broker may set other limits than these, up to what D1 holds (#1584, docs/broker.md). Mesa's sets none and keeps the ones here. A Mac takes a larger share only where the Broker's `/about` says so.

### Request links (2026-12-30, #1963)

An API Studio request uses the existing link, store, expiry, owner token and audience rules. It has no session, so creating a placeholder transcript would give the recipient misleading actions such as Continue. The version 3 payload identifies an API request and contains one sanitized Postman template. Version 1 sessions and the version 2 company envelope keep their existing meaning. An older client may need an update to read the new payload.

The sender previews exactly what will leave the Mac. Confirmation covers the draft, route choice, audience and destination. A request link is immutable. Revoke it to stop future access, or create a new link for edits. A recipient treats the payload as untrusted input and rebuilds the permitted template before review. No code, send, session continuation or workspace write follows from opening a link. The CLI share_request fixture exercises preview, publication, read and revocation with a test store.
