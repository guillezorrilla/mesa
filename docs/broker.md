# The Broker's addresses

Mesa's hosted Broker (CONTEXT.md, ADR-0014) is one Worker with two addresses. Both reach the same code, secrets, databases and pairings.

| Address | Who has it |
| --- | --- |
| `https://mesa-broker.guillecoto94.workers.dev` | Every Mesa up to and including 1.0.0, every phone paired with one, and the vendors' app registrations. It has no end date |
| `https://broker.mesaai.dev` | The site's share page, and every Mesa after 1.0.0 (`BROKER` in `rust/mesa-core/src/sources/fetch.rs`) |

**Never take the old one away.** Naming a route in `apps/broker/wrangler.toml` makes Wrangler turn the `workers.dev` address off at the next deploy, unless the file says `workers_dev = true`. The old address also has the Worker's `name` in it. `apps/broker/src/deploy.test.ts` holds both. Do not turn it off in the dashboard either.

A Pairing and a Share keep the address they were made at. So neither address may go.

A company whose rules set `broker.url` allows that one address alone. One that names either of these two shuts out pairings and shares made at the other: people pair again, and an old share is not updated but made anew. Without `broker.url` both work.

## How it moved, in order

Steps 1 and 2 were done on 2026-12-22.

1. The owner deploys the Broker with both addresses: `pnpm -C apps/broker run deploy`. Cloudflare makes the DNS record and the certificate.
2. Check both from outside: `/terms`, a Share of invented content, a Pairing's socket, and the `redirect_uri` that `/authorize/<source>?state=a.2000` names for each source. The domain has Cloudflare protections of its own, set apart from those of `workers.dev`.
3. Merge the change that moves the share page and the app. The page moves with the merge, the app with its next release.

To undo step 3, revert the change; the old address still answers. To undo step 1, only after that and only while no released app has the new address: remove `broker.mesaai.dev` under the Worker's Settings > Domains & Routes, and take the route out of `wrangler.toml`, or the next deploy brings it back.

## The callback at each vendor

A vendor sends a person back only to an address registered with it. The Broker decides which, for every app old and new: `<SOURCE>_CALLBACK` in `wrangler.toml`. All five name the old address. So an app can use either address with no change at a vendor, and there is no hurry with this list. A Broker without the variable uses the address it was asked at.

For the owner, one at a time. Add, never replace, and keep the old one first:

| Order | Where | Add | More than one? |
| --- | --- | --- | --- |
| 1 | GitHub: the GitHub App Mesa for Tickets, Callback URL | `https://broker.mesaai.dev/callback/github` | Yes, up to 10 |
| 2 | Linear: Settings > API > OAuth applications, Mesa, Callback URLs | `https://broker.mesaai.dev/callback/linear` | Yes, by its documents |
| 3 | Notion: the developer portal, the connection Mesa, Redirect URIs | `https://broker.mesaai.dev/callback/notion` | Yes, by its documents |
| 4 | Atlassian: the developer console, Mesa, Authorization, Callback URL | `https://broker.mesaai.dev/callback/atlassian` | Its documents do not say |
| 5 | ClickUp: Settings > ClickUp API, the app Mesa, Redirect URL | `https://broker.mesaai.dev/callback/clickup` | Its documents do not say |

Then, for each vendor that has both:

1. Change its `<SOURCE>_CALLBACK` to the new address, and deploy.
2. Connect that source once on a throwaway profile.
3. If the vendor refuses, set it back and deploy. Existing connections are not touched: renewing a token names no callback.

Someone who is between the sign-in page and Mesa at that moment may have to sign in again. Where a vendor takes only one, leave it at the old address: nothing is lost.

At Atlassian and Notion the privacy link can become `https://mesaai.dev/privacy`; the Broker's own `/privacy` leads there.

## A Broker of your own

`wrangler.toml` names Mesa's addresses. Before you deploy it to another account, take out `workers_dev`, `[[routes]]` and `[vars]`, and put in your own database ids. With the callbacks left in, your vendors would be told to send people to Mesa's Broker, and refuse. `/privacy` leads to Mesa's policy; if your vendor apps are open to others, give them a policy of your own.

## A Broker on this Mac

`wrangler dev` reads the same `wrangler.toml`, so a sign-in there needs its callback in `apps/broker/.dev.vars`, such as `GITHUB_CALLBACK=http://localhost:8787/callback/github`.

## A rate rule in front: off

Cloudflare's free plan has one rate limiting rule for the domain at no cost. It counts one network address over 10 seconds and blocks it for 10. On that plan a rule matches by path and not by host, so it would cover the site as well as `broker.mesaai.dev`, and never the `workers.dev` address. The Broker has limits of its own on feedback, installs, pairings and shares, so the rule is off. If someone floods the new address: the domain's Security > Security rules > Create rule > Rate limiting rule, for example every path, 200 requests in 10 seconds, Block. Deleting it undoes it. Only the owner turns it on.

## Cost

A custom domain has no charge that Cloudflare names. Both addresses share the account's free 100,000 requests a day, past which requests fail and nothing is billed.
