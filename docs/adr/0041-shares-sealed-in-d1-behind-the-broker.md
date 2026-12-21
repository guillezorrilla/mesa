# ADR-0041: Shares are sealed on the Mac and kept in D1, behind the Broker

Status: accepted
Date: 2026-12-21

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
- The key is only in the link's fragment, `https://<site>/s/<id>#<key>`, which a browser does not send to a server. An update keeps the id and the key.
- The Broker makes the id (128 random bits) and the owner token (256 random bits). The Mac keeps the token in the Keychain; the Broker keeps its hash.

### The limits

| Limit | Number |
| --- | --- |
| One share, sealed | 1,000,000 bytes |
| Expiry | 7 days by default, 30 at most, counted again from an update |
| One network address, a day | 20 uploads and 10 MB |
| One network address, a minute | 5 uploads, 60 views (approximate) |
| Everyone, a day | 1,000 uploads and 40 MB |
| Everyone, held at once | 400 MB, under D1's 500 MB for one database |

- An update counts as an upload. MB in the daily and total caps is a million characters of stored text, which is a third more than the sealed bytes. Days are UTC.
- **There is no cap for each installation.** The client makes up its installation ID, so such a cap is passed by making up another. A share does not send the ID, which also keeps the install count anonymous (ADR-0026). This changes the epic's plan and #1371's `POST /shares`.
- The daily and total caps are checked and counted in the same D1 batch as the write, so they hold strictly. The address is counted under a hash with a salt made each day; both are deleted the next day.
- Expired shares are not served, and a daily sweep deletes them.

### Cost

The worst month for Mesa's store is **$0**. What fails instead is new shares, or the Broker for the rest of the day.

### Floods

Sharing uses the same 100,000 requests a day as the phone and source sign-in, and a flood of any Broker path can use them up until 00:00 UTC. Nothing in the Broker can prevent that, because a refused request is already counted. This is accepted: it is true today without sharing, and it costs an outage and not money. The way out, if it happens, is a domain of the Broker's own with a blocking rule in front.

### A share reported as abusive

Mesa **can**:

- remove a share by its id, on a report alone and without proof;
- turn all sharing off, uploads and views, with the Worker variable `SHARING=off`;
- count on the size cap and the expiry to limit what a share can hold and for how long.

Mesa **cannot**:

- read a share, so it cannot scan one, check a report or look for others like it;
- say who made it, or stop the same content being shared again;
- recall what was already opened, or erase the sealed text from D1's 7 days of Time Travel.

A report carries the id and never the key, through the feedback route (ADR-0025).

### A share is untrusted, and so is redaction

- The viewer draws text only, under a content security policy, with no remote image and no third-party script. A reader stops unpacking at 20 MB.
- Continuing from a share gives it to the agent as fenced data, in a session without skipped permissions. Nothing in it sets a flag, a permission mode, a hook or a command.
- Sharing refuses while the redacted text still holds one of the Guardrail's key shapes: in the spike 29 of 128 real shares did. It shows what will leave first, and says that anyone with the link can read it.

### An own bucket

- One S3-compatible client serves AWS S3, R2, Backblaze B2, MinIO and Google Cloud Storage, the last through its XML API with an HMAC key. No Google client is written.
- **Signed links only**, 7 days at most. The bucket stays private. #1374's `--public` is dropped.
- The key may put, get and delete objects under one prefix, and not list, where the provider can say so (R2 cannot). It stays in the Keychain. Mesa says that the bucket's owner pays for downloads and that it cannot cap them.

## Not chosen

- **R2.** It needs a subscription with a payment method, charges past the free amount and has no spending stop, so a bug in the Broker's own caps would be a bill. Real shares are too small to need it.
- **Durable Objects.** They cannot bill either, but they would share storage, rows and requests with the phone's Pairings.
- **Proof of work for uploads.** It slows an attacker's machine very little. It can be added later with no change to the link.
- **A second Cloudflare account for shares.** It would keep a flood from the phone, but Cloudflare's terms forbid getting round usage limits.

## Consequences

- #1371 builds to these numbers, with two changes: `POST /shares` takes no installation ID, and the browser may keep a share for 5 minutes, since a cache on a `workers.dev` Worker saves no request.
- #1374 builds without `--public`, and its viewer has a Report button.
- The Broker's privacy page must say that sealed shares are kept until they expire, and that a salted hash of the uploader's address is kept for a day.
- A few people acting together can use up a day's uploads. Links already sent still open, and an own bucket still works.
- The size, expiry and caps are constants in the Broker and can change without a new link format. The algorithm can change only with a new version in the associated data.
- #1371 must check that a share at the size cap stays inside 10 ms of CPU on the deployed Broker. If it does not, the cap comes down.
