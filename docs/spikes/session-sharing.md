# Session sharing: where shares are kept and what they cost

Date: 2026-12-21. Issue #1370, epic #1368, decision [ADR-0041](../adr/0041-shares-sealed-in-d1-behind-the-broker.md).

## Question

Where does Mesa's store keep a share on Cloudflare's free plan, how big is a real share, what do a share and a view cost the Broker, and can anyone turn sharing into a bill or an outage? Can a person's own Google Cloud Storage bucket be reached with the S3 client?

## Answer

- **Store: D1, in a database of its own, on the Workers Free plan.** It fails when its allowance is used up and never charges. R2 needs a subscription bought with a payment method, and charges past its free amount.
- **Size: small.** The median real share is 26 KB sealed, the largest of 128 is 447 KB. A cap of 1,000,000 sealed bytes refuses none of them.
- **Cost: one Broker request each** to share, update, view or remove.
- **Worst bill for Mesa's store: $0 a month**, while the account stays on Workers Free.
- **What cannot be stopped:** a flood of requests to the Broker's address uses up the day's requests for everyone, the phone and source sign-in included. That is so today, without sharing.
- **Google Cloud Storage needs no client of its own**, by its docs. It was not run live.

## What the docs say

Every page was read itself, in full text, on 2026-12-21. Text in quotation marks is the page's.

### Limits and what happens past them

| | R2 | D1 | Durable Objects (SQLite) |
| --- | --- | --- | --- |
| Free storage | "10 GB-month / month" | "5 GB (total)"; one database at most "500 MB (Free)" | "5 GB (total)" |
| Free writes | "1 million requests / month" (Class A) | "100,000 / day" rows | "100,000 / day" rows |
| Free reads | "10 million requests / month" (Class B) | "5 million / day" rows | "5 million / day" rows |
| Largest value | 5 GiB in one upload | "2,000,000 bytes (2 MB)" a row | 8 MB a row |
| Requests | the Worker's | the Worker's | the Worker's, and "100,000 / day" of its own |
| Past the free amount | **charged** | **fails** | **fails** |
| Payment method | **needed** | not needed | not needed |

- **R2 charges.** "You are billed for your usage on a monthly basis" ([Get started](https://developers.cloudflare.com/r2/get-started/)). Storage is $0.015 per GB-month and becomes $0.0185, for new subscriptions on 2027-01-01 and existing ones on 2027-03-15; Class A is $4.50 and Class B $0.36 per million; egress is free ([Pricing](https://developers.cloudflare.com/r2/pricing/)).
- **R2 needs a payment method.** "You need a Cloudflare account with an R2 subscription", got by "Complete the checkout flow" ([Get started](https://developers.cloudflare.com/r2/get-started/)), and "A primary payment method is required to purchase Cloudflare products and services" ([Create billing profile](https://developers.cloudflare.com/billing/get-started/create-billing-profile/)). No R2 page read says it in one sentence; this is the two together.
- **R2 has no spending stop.** Spending limits are for "Workers and Durable Objects", with "Support for more products is coming soon" ([Spending limits](https://developers.cloudflare.com/billing/manage/spend-management/)). Budget alerts "do not pause or limit usage" ([Budget alerts](https://developers.cloudflare.com/billing/manage/budget-alerts/)).
- **D1 fails.** "When your account hits the daily read and/or write limits, you will not be able to run queries against D1." At the storage limit "you will need to delete unused databases or clean up stale data before you can insert new data". "Free daily usage limits reset at 00:00 UTC" ([Pricing](https://developers.cloudflare.com/d1/platform/pricing/), [Limits](https://developers.cloudflare.com/d1/platform/limits/)).
- **Durable Objects fail.** "If you exceed any one of the free tier limits, further operations on your Durable Objects may fail with an error" ([Pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/), [Limits](https://developers.cloudflare.com/durable-objects/platform/limits/)).
- **The Worker fails.** "Accounts on the Workers Free plan have a daily request limit of 100,000 requests, resetting at midnight UTC." Past it Cloudflare answers Error 1027. CPU is 10 ms a request ([Limits](https://developers.cloudflare.com/workers/platform/limits/)). The limit is the account's, so a second Worker in it adds nothing.
- **Static pages are free.** "Requests to static assets are free and unlimited" ([Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/)), so the viewer page costs the Broker nothing.

### What this corrects

The figures in #1370 were from search summaries. R2's possible card is confirmed. D1's 5 GB is the account's, and one free database stops at 500 MB. Durable Object storage has D1's allowances, but the phone's Pairings already live in it.

### Why D1 and not Durable Objects

Both fail rather than bill. Shares in Durable Objects would spend the same 5 GB, 100,000 rows and 100,000 requests a day as the Pairings, so a flood of shares could fill what the phone writes to. D1 has its own allowances, which today only the install count uses (ADR-0026), and that is the one feature a used-up D1 day would stop. A database of its own also has a ceiling Cloudflare enforces: 500 MB.

One thing decides how a share is stored. D1 hands a `BLOB` back as an array of numbers and takes one with `Array.from` ([Workers API](https://developers.cloudflare.com/d1/worker-api/)). Timed in Node 24 on an Apple M4 Pro with 1,000,000 bytes, median of 60:

| Kept as | Write | Read |
| --- | --- | --- |
| `BLOB` | 16.2 ms | 4.6 ms |
| base64url `TEXT` | 1.7 ms | 1.1 ms |

The free plan allows 10 ms, so shares are kept as base64url text, a third larger. This stands in for a Worker's CPU and is not a reading of one: #1371 checks a share at the cap on the deployed Broker.

## How big a share is

**Which sessions.** The owner's default profile holds 128 ended interactive Claude Code sessions whose transcript is still on disk. They were put in order of transcript size and 20 taken at even steps, smallest and largest included. Read only, on 2026-12-21.

**What was counted.** A share as #1371 describes it: every prompt and reply, each step's line, up to 2,000 characters of each tool call's output, and the Session diff.

- **Raw:** that, as JSON (`mesa chat`, `mesa diff` and the Rust transcript reader).
- **Redacted:** after `redact::payload` (`rust/mesa-core/src/shared/text/redact.rs`) with the profile's keys and home folder.
- **Compressed:** `gzip -6`. Sealing adds 28 bytes, a nonce and a tag.

The program was a throwaway outside the repo that printed only session ids, counts and bytes.

| # | Transcript | Prompts and replies | Steps | Diff | Raw | Redacted | Compressed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 428,342 | 3 | 8 | none | 4,791 | 4,689 | 1,987 |
| 2 | 1,443,583 | 6 | 82 | 0 | 67,926 | 67,909 | 20,915 |
| 3 | 1,714,398 | 7 | 13 | 1,992,364 | 2,051,470 | 2,051,470 | 431,294 |
| 4 | 2,669,586 | 15 | 157 | 0 | 127,624 | 127,352 | 33,915 |
| 5 | 2,795,326 | 8 | 80 | none | 35,390 | 34,897 | 10,194 |
| 6 | 3,682,403 | 22 | 134 | none | 54,832 | 53,965 | 14,704 |
| 7 | 4,717,454 | 29 | 44 | 0 | 40,031 | 39,844 | 14,416 |
| 8 | 6,027,001 | 23 | 66 | 11,963 | 92,144 | 90,920 | 27,770 |
| 9 | 6,069,396 | 10 | 101 | 0 | 87,846 | 87,387 | 22,497 |
| 10 | 10,143,511 | 10 | 176 | none | 119,022 | 118,104 | 23,762 |
| 11 | 10,511,064 | 12 | 104 | none | 59,457 | 58,658 | 16,898 |
| 12 | 12,502,589 | 4 | 82 | 89,683 | 119,751 | 119,207 | 30,686 |
| 13 | 13,369,675 | 40 | 53 | 0 | 74,093 | 73,702 | 24,772 |
| 14 | 14,425,572 | 8 | 75 | 11,963 | 54,710 | 53,673 | 17,436 |
| 15 | 20,523,653 | 17 | 252 | none | 148,309 | 147,782 | 30,924 |
| 16 | 21,866,022 | 6 | 45 | none | 25,662 | 25,526 | 8,340 |
| 17 | 33,219,966 | 11 | 144 | 166 | 92,895 | 90,498 | 22,151 |
| 18 | 49,355,081 | 14 | 56 | 1,045,118 | 1,093,488 | 1,093,165 | 298,992 |
| 19 | 116,066,258 | 4 | 22 | none | 15,744 | 15,387 | 6,372 |
| 20 | 329,091,427 | 13 | 259 | 201 | 106,174 | 102,383 | 26,109 |

All sizes are bytes. "none" is a session whose diff no longer reads, for example because its worktree is gone. Some large diffs are not the session's own work: a session that ran in a shared checkout gets whatever that checkout holds now.

| Bytes | Median | 90th percentile | Largest |
| --- | --- | --- | --- |
| The 20, raw | 80,970 | 148,309 | 2,051,470 |
| The 20, redacted | 80,545 | 147,782 | 2,051,470 |
| The 20, compressed | 22,324 | 33,915 | 431,294 |
| All 128, raw | 102,955 | 1,093,488 | 2,100,974 |
| All 128, redacted | 100,949 | 1,093,165 | 2,100,923 |
| All 128, compressed | 26,109 | 298,992 | 447,204 |

What this shows:

- **The diff decides the size.** Without a large diff, a share in the table is under 35 KB however long the session.
- **The transcript must not be shared whole.** Redacted and compressed, the 20 transcripts have a median of 2.2 MB and reach 66.6 MB.
- **Redaction barely changes the size**, and it misses things. 29 of the 128 shares, 5 of the 20, still held text shaped like a key after it (`guardrail_patterns::secret`). Some may be examples or test data; none was looked at. `redact::payload` knows the profile's own keys, fields named like a secret and the home folder, and not the eight key shapes the Guardrail blocks on.

## What a share costs the Broker

Rows are estimated from D1's rule that an index adds a row, for the tables ADR-0041 describes.

| Action | Broker requests | D1 rows written | D1 rows read |
| --- | --- | --- | --- |
| Share | 1 | about 7 | about 4 |
| Update | 1 | about 5 | about 4 |
| View | 1 | 0 | about 2 |
| Remove, or expire in the daily sweep | 1, or a part of the sweep's 1 | about 4 | about 2 |
| Refused (too big, over a cap, unknown id) | 1 | 0 | 0 to 4 |

A view sends no custom header, so the browser makes no CORS preflight. The page around it is static and free.

### Beside the phone's traffic

This is read from the code, not from the account's analytics, which only the owner sees.

- **A paired Mac** dials the Broker every 5 minutes (`REDIAL_MS`, `rust/mesa-core/src/phone/serve/mod.rs`): 288 requests a day if it never sleeps. The phone's opens and pushes add some; 300 is assumed below. Messages inside an open socket are not Worker requests.
- **Atlassian** refreshes about hourly in use: at most 24 a day for each person. Other sources need fewer.
- **The install count** is 1 a day for each install.

| Paired Macs, Atlassian users, installs | Used a day | Left for sharing |
| --- | --- | --- |
| 10, 10, 100 | 3,340 | 96,660 |
| 50, 50, 500 | 16,700 | 83,300 |
| 100, 100, 1,000 | 33,400 | 66,600 |
| 150, 150, 1,500 | 50,100 | 49,900 |

- **Shares a day:** 1,000 uploads, set by the cap below and not by requests. By bytes, 40 MB a day is about 1,150 median shares, or 30 at the size cap.
- **Views a day:** what is left. In the third row, 1,000 uploads and 1,000 removals leave about 64,600 views.
- **Shares held at once:** about 11,500 median ones in 400 MB, or 300 at the size cap.

The phone meets another limit first. Each dial also costs the Durable Object a request, an alarm and a twentieth for its first frame, about 590 a day for each Mac, so about 170 Macs that never sleep use up the 100,000 Durable Object requests. Sharing does not touch those.

## Security and cost

### Who can reach the store

The store has no public address. D1 is reached only through the Broker's binding, for reads and writes. No credential, database id or upload link reaches a client, and none is needed.

### What limits an uploader nobody knows

The epic's daily cap for each installation is no limit: the client makes up its installation ID, so a new ID is a new allowance. Sending it would also tie shares to an install count that ADR-0026 calls anonymous. So a share does not send it. All of these are checked inside the upload's one request:

| Limit | What it stops | What it costs |
| --- | --- | --- |
| Rate limit on the address, 5 uploads a minute | a burst from one place | nothing in D1; "Rate limits are approximate and apply separately in each Cloudflare location" ([Rate Limiting](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)) |
| 20 uploads and 10 MB a day for each address (an IPv6 /64 counts as one) | one person taking the whole day | 2 of the rows written |
| 1,000 uploads and 40 MB a day for everyone | many addresses together | 1 row written |
| 400 MB held at once | slow filling over weeks | 1 row written |
| 1,000,000 sealed bytes a share, 30 days at most | using it as a file host | nothing |

The daily and total caps hold strictly: a D1 database "processes queries one at a time", so the check and the write go in one batch. The Broker counts an address under an HMAC of the day and the address, keyed by a Worker secret, and deletes the rows the next day. The key is never in D1: IPv4 addresses are few enough to guess, so a salt kept beside the hashes would undo them. D1's Time Travel can bring deleted rows back for 7 more days, so the privacy page must say up to 8 days.

**What is left:** four addresses that send 10 MB each use up the day's 40 MB, and nobody can share until 00:00 UTC. Kept up for days, the same fills the 400 MB, and new shares wait for old ones to expire or for the owner to delete them. That is an outage of new shares alone. It costs nothing, and links already sent still open.

**Proof of work was not chosen.** It can be checked with no extra request, but a puzzle a laptop solves in a second slows a rented machine very little. It could be added in front of the same caps if they are ever used up on purpose.

### The worst bill

| Store | At the limit | Worst month |
| --- | --- | --- |
| **D1 on Workers Free (chosen)** | requests fail | **$0** |
| Durable Objects on Workers Free | requests fail, the phone's too | $0 |
| R2, with only the Worker's 100,000 requests a day in the way | charged | about $43 |
| R2, with the Broker's own stops | charged if a stop has a bug | $0 when they hold |

R2's $43 is a flood of 1 MB uploads for 31 days. That is 3.1 million Class A operations, 3 million charged after rounding up, $13.50; and storage averaging about 1,600 GB, about $29.40 at $0.0185. If uploads went to R2 directly by signed link, the Worker's limit would not apply and there would be no worst case.

If R2 is ever chosen, the Broker must refuse uploads at 8 GB held or 700,000 Class A operations in a month, and views at 8 million Class B operations.

**This rests on the plan.** ADR-0014 records the Broker on the free plan; the account was not opened to check. On Workers Paid, D1, Durable Objects and requests all charge past what is included. Cloudflare's spending limit covers Workers and Durable Objects, not D1, and "does not guarantee a maximum invoice amount". Moving the account to Workers Paid therefore needs this section done again first.

### Floods

**A flood of share requests cannot be kept from taking the phone and source sign-in down.** They share one address and one allowance of 100,000 requests a day, and two requests a second use it up in 14 hours. A request the Broker refuses has already been counted, so rate limits, caps and an off switch do not help. This does not come with sharing: any path on the Broker can be flooded today.

When it happens, requests fail until 00:00 UTC. The phone's relay stops at the Mac's next dial, within 5 minutes; a phone already on the Direct path keeps working. A source's access token works until it expires.

What the owner could do:

1. **Put the Broker on a domain of its own, with a rule in front.** A `workers.dev` address is "intended for personal or hobby projects that aren't business-critical" ([workers.dev](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/)). A free zone has one rate limiting rule, by address over 10 seconds ([Rate limiting rules](https://developers.cloudflare.com/waf/rate-limiting-rules/)), and custom rules. The pages read do not say outright that a request blocked there is not counted as a Worker request, so check that first. It needs a domain, and every installed Mesa has the old address.
2. **Move to Workers Paid**, which turns an outage into a possible bill. Not advised.
3. **A second free Cloudflare account for shares.** Not advised: Cloudflare's [terms](https://www.cloudflare.com/terms/) forbid use "intended to circumvent Service-specific usage limits, quotas, or other restrictions".

### Reads

- A view costs one request and about two rows, never money, however popular the link. 100,000 views a day read about 200,000 of D1's 5 million rows.
- Views have their own rate limit, 60 a minute for each address. It protects D1, not the day's requests.
- **A cache would not help.** On a Worker, Cloudflare's cache runs after the request is counted, and the docs promise it only for Workers on custom domains ([Cache](https://developers.cloudflare.com/workers/runtime-apis/cache/)). The browser may keep a share for 5 minutes, so a reload costs nothing and a removed share is gone from it soon.
- **Off switches.** For everything: the Worker variable `SHARING=off`, set in the Cloudflare dashboard, which answers 503 before D1 is read, for views and uploads. Removal stays open, so a sharer can still take a share down. For one share: the owner deletes its row by id, in the dashboard's D1 console or with `wrangler d1 execute mesa-shares --remote`. Neither needs a new version of Mesa. The bytes held are summed again by the daily sweep, so a row deleted by hand is counted out.

### Harmful content

Mesa holds text it cannot read, so it cannot scan, search or judge it.

- **A report** names the share's id. The viewer's Report button will send the id alone through the feedback route (ADR-0025) to the owner's private repo, never the key.
- **The owner removes it by id**, without proof: the sharer still has the session, so a wrong removal costs little.
- **It cannot** find copies under other ids, stop the same content being shared again, or say who shared it: only a keyed hash of the address was kept, for a day.
- **After removal** nothing is served, but D1 can restore any database to "any minute within the last 7 days on the Workers Free plan" ([Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/)), so the sealed text can be recovered by the account's owner for a week.
- **A share in someone's own bucket is out of reach.** Mesa's viewer page opens it, but removing by id and `SHARING=off` do not touch it. A report has to go to the bucket's provider, and the viewer says so on such a link in place of the Report button.
- **As a file host it is poor:** 1 MB, 30 days, sealed text that only the viewer decodes. The Broker will answer with `Content-Disposition: attachment`, `nosniff` and CORS for the viewer's origin alone, so a share cannot be embedded as an image or opened as a page. A person can still pass sealed files around with a program of their own.

### The reader

A share is a stranger's text, whoever sent the link. What #1371 and #1374 are to build:

- **In the viewer:** text is drawn as text, with no raw HTML, no remote image and no third-party script. A content security policy allows the page's own script and a fetch from the Broker only. A header cannot name a bucket that only the link knows, so links to an own bucket get a page of their own with a wider rule. The page says a person shared this, not Mesa.
- **Unpacking:** a small sealed file can unpack to a huge one, so a reader stops at 20 MB. The largest real share is 2.1 MB.
- **Continuing from one:** the text goes to the agent as fenced, untrusted data, and nothing in a share sets a flag, a permission mode, a hook or a command. The fence is an instruction to a model and not a sandbox (ADR-0040), so the session starts without skipped permissions. Applying the diff is a separate choice, in a new worktree.

### The sharer

- **Anyone with the link can read the share**, and can forward it. The key is in the link, so it is wherever the link is: a chat's history, a browser's history, a synced profile.
- **Removing a share does not recall it** from anyone who opened it.
- **Redaction cannot catch** a key the profile does not list, a password in a sentence, a customer's name or data, an internal address, or private code. The measurement above shows it leaving key shapes in.
- **So** a share also has the Guardrail's key shapes replaced by `***`, says how many it replaced, and shows what will leave before it leaves.

### An own bucket

- **Signed links should be the only choice.** The bucket stays private, a link opens one object, and it ends by itself: S3, R2 and Google all stop at 7 days. A public prefix has no end, needs the bucket's public access opened, and one hammered object bills until someone notices. This drops `--public` from #1374. The cost is that a link must be made again after 7 days.
- **Permissions**, for one prefix of one bucket: `s3:PutObject`, `s3:GetObject` and `s3:DeleteObject` on S3; `storage.objects.create`, `storage.objects.get` and `storage.objects.delete` on Google, in a custom role on a service account. Never list. R2's narrowest token that writes, "Object Read & Write" for one bucket, can also list ([tokens](https://developers.cloudflare.com/r2/api/tokens/)), so an R2 bucket should hold shares and nothing else.
- **The access key and secret stay in the Keychain.** A signed link holds the access key's id and a signature, never the secret.
- **The bucket's owner pays for downloads.** On Google, $0.12 per GiB to most of the world ([pricing](https://cloud.google.com/storage/pricing)): a 1 MB share fetched a million times in its 7 days is about $112. S3 gives the first 100 GB a month free, then charges ([pricing](https://aws.amazon.com/s3/pricing/)). R2 charges no egress, only $0.36 per million reads. Mesa cannot cap this and says so when the store is set. Removing the object stops it.

### Threats

| Who | What they try | What stops it | What remains |
| --- | --- | --- | --- |
| A stranger | upload until it costs money | a plan that cannot bill, caps on bytes and uploads | nothing to pay |
| A stranger with new installation IDs | get round a cap | no cap uses the ID; address and global caps | many addresses can use up the day's uploads |
| A flooder | take the Broker down | nothing on `workers.dev` | sharing, the phone's relay and sign-in fail until 00:00 UTC |
| A popular or hammered link | run up reads | no egress or read fees, an off switch | it spends the day's requests |
| Someone guessing ids | read or remove shares | 128-bit random ids, a 256-bit key, a 256-bit owner token | nothing practical |
| Whoever runs or breaks into the store | read shares | the key never reaches the Broker | sizes, times and ids; they can delete or withhold |
| A person hosting files or harm | use Mesa as a host | size, expiry, download headers, removal by id | up to 30 days unless reported |
| A hostile sharer | run script in the viewer | text only, content security policy | convincing text |
| A hostile sharer | instruct the reader's agent | fenced data, permissions not skipped | a model may still follow it |
| A thief of an own bucket's key | read, change or fill the bucket | the Keychain; put, get and delete under one prefix, no list | they can upload until the key is revoked, and the bucket's owner pays |
| Anyone with an own bucket's link | download it over and over | a signed link of 7 days at most, for one object | the bucket's owner pays until it ends or is removed |
| A reader | pass the link on | nothing | it is a bearer link |
| A changed viewer page | send the key away | the site's deploys are the owner's | the page is trusted code |

## Google Cloud Storage with the S3 client

By its docs, the S3-compatible XML API with an HMAC key does all five things the own-bucket issue needs. **No native client is needed.** No bucket was made or called: #1374's `mesa share store test` is the live check.

| Need | What the docs say |
| --- | --- |
| Sign as S3 does | "Using AWS4-HMAC-SHA256 indicates that you are using an HMAC V4 signature and you intend to send x-amz-* headers"; endpoint `https://storage.googleapis.com`, region `auto` ([migration](https://cloud.google.com/storage/docs/aws-simple-migration)) |
| Put | "The uploaded object replaces any existing object with the same name" ([put](https://cloud.google.com/storage/docs/xml-api/put-object-upload)); replacing needs `storage.objects.delete` as well as `storage.objects.create` ([permissions](https://cloud.google.com/storage/docs/access-control/iam-permissions)) |
| Get | [get](https://cloud.google.com/storage/docs/xml-api/get-object-download), by the same XML API |
| Delete | answers 204, or 404 `NoSuchKey` ([delete](https://cloud.google.com/storage/docs/xml-api/delete-object)) |
| Signed links | a signed URL works with an HMAC key, and with `x-amz-*` parameters the algorithm is `AWS4-HMAC-SHA256` ([signatures](https://cloud.google.com/storage/docs/authentication/signatures)); "The longest expiration value is 604800 seconds (7 days)" ([signed URLs](https://cloud.google.com/storage/docs/access-control/signed-urls)) |
| CORS for the viewer | "XML API endpoints only allow CORS requests based on the configuration on the bucket" ([CORS](https://cloud.google.com/storage/docs/cross-origin)) |

Three things to tell the person who sets one up:

- The HMAC key belongs to a service account, "can only be used to make requests to the XML API", and its secret is shown once ([HMAC keys](https://cloud.google.com/storage/docs/authentication/hmackeys)).
- They set the CORS rule themselves (GET, the viewer's origin), so Mesa needs no permission over the bucket.
- New buckets keep deleted objects for 7 days ([soft delete](https://cloud.google.com/storage/docs/soft-delete)). A removed share stops opening at once but stays recoverable until then.

## Not checked

- Nothing was deployed and no Cloudflare, AWS or Google account was opened or changed.
- The Broker's real traffic, and that its account is still on Workers Free.
- D1's real CPU use for a share at the size cap.
- Google's signed links and CORS against a real bucket.
