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

A vendor sends a person back only to an address registered with it. The Broker decides which, for every app old and new: `<SOURCE>_CALLBACK` in `wrangler.toml`. All five name the new address since 2026-12-23, so an app can use either address with no change at a vendor. The old callbacks stay registered, so one can be set back. A Broker without the variable uses the address it was asked at.

How it was done, one at a time. Add, never replace, and keep the old one first:

| Order | Where | Add | More than one? |
| --- | --- | --- | --- |
| 1 | GitHub: the GitHub App Mesa for Tickets, Callback URL | `https://broker.mesaai.dev/callback/github` | Yes, up to 10 |
| 2 | Linear: Settings > API > OAuth applications, Mesa, Callback URLs | `https://broker.mesaai.dev/callback/linear` | Yes, by its documents |
| 3 | Notion: the developer portal, the connection Mesa, Redirect URIs | `https://broker.mesaai.dev/callback/notion` | Yes, by its documents |
| 4 | Atlassian: the developer console, Mesa, Authorization, Callback URL | `https://broker.mesaai.dev/callback/atlassian` | Its documents do not say |
| 5 | ClickUp: Settings > ClickUp API, the app Mesa, Redirect URL(s) | `broker.mesaai.dev`, the host alone, on a line of its own | Yes |

Then, for each vendor that has both:

1. Change its `<SOURCE>_CALLBACK` to the new address, and deploy.
2. Connect that source once on a throwaway profile.
3. If the vendor refuses, set it back and deploy. Existing connections are not touched: renewing a token names no callback.

A page that asks to allow Mesa does not prove the callback: ClickUp shows it, and refuses an unknown address only after a workspace is chosen. Finish the sign-in.

Tried on 2026-12-23 with real accounts, after the deploy. An app at the old address: GitHub, Linear, Notion and ClickUp connected. An app at the new one: GitHub connected. GitHub and Linear renewed at both. **Atlassian (not finished)**: it showed its page for the new callback, and nobody completed the sign-in.

Someone who is between the sign-in page and Mesa at that moment may have to sign in again. Where a vendor takes only one, leave it at the old address: nothing is lost.

At Atlassian and Notion the privacy link can become `https://mesaai.dev/privacy`; the Broker's own `/privacy` leads there.

## A Broker of your own

For a company that wants shared sessions, phones and ticket sign-ins to pass through its own Cloudflare account. You never need one: Mesa's costs nothing. The Broker runs on Cloudflare only.

**Cloudflare bills your company, not Mesa.** The free plan is enough to start, and fails instead of billing. What a paid plan raises is [below](#limits-and-plans).

The code is Mesa's; the configuration is yours. `apps/broker/wrangler.company.toml` holds no address, database or callback of Mesa's, and its Worker and its database have names of their own, so a deploy to the wrong account cannot replace Mesa's server. Your copy of it is `wrangler.own.toml`, which git ignores, so a `git pull` updates Mesa and leaves your settings alone. Never deploy `wrangler.toml`: that one is Mesa's own.

### Set it up

You need a Cloudflare account, git, Node and pnpm. In a terminal:

```sh
git clone https://github.com/guillezorrilla/mesa && cd mesa && pnpm install
cd apps/broker
cp wrangler.company.toml wrangler.own.toml
pnpm exec wrangler login
pnpm exec wrangler d1 create mesa-company-shares
```

The last one prints a database id. If it asks to add the database to a file, say no. Put the id in `wrangler.own.toml`, in place of `PUT-YOUR-DATABASE-ID-HERE`. Then:

```sh
pnpm exec wrangler d1 migrations apply mesa-company-shares --remote -c wrangler.own.toml
pnpm exec wrangler deploy -c wrangler.own.toml
openssl rand -hex 32 | pnpm exec wrangler secret put SHARES_ADDRESS_KEY -c wrangler.own.toml
```

The deploy prints the address, such as `https://mesa-company-broker.larkfield.workers.dev`. Look at `<address>/about` in a browser: it says `"broker":"mesa"` and which parts are set up. Then give the address to Mesa: **Settings > Organization > Set up Mesa for a company**, the step **Server**. Mesa asks the address before it keeps it. In a terminal:

```sh
echo '{"broker.url": "https://mesa-company-broker.larkfield.workers.dev"}' | mesa company set server
mesa company check server --json
```

To update it later: `git pull`, `pnpm install`, the migrations line and the deploy line again. To use an address of your own domain, add it as a custom domain of the Worker, and set the callbacks [below](#ticket-tools-each-optional) to the address you registered.

### Ticket tools, each optional

A ticket tool signs people in through an app registered with it. Mesa's apps answer only at Mesa's Broker, so yours needs its own, one for each tool your people use. Without one, Mesa says that the tool is not set up at your server, and all else works.

For each: make the app, give it the callback `<address>/callback/<tool>`, and store its client id and secret with `pnpm exec wrangler secret put <NAME> -c wrangler.own.toml`.

| Tool | What to make there | Callback ends in | The two secrets |
| --- | --- | --- | --- |
| Atlassian | An OAuth 2.0 (3LO) app in the developer console, with sharing on, and the scopes in `apps/broker/src/oauth/providers.ts` | `/callback/atlassian` | `ATLASSIAN_CLIENT_ID`, `ATLASSIAN_CLIENT_SECRET` |
| Notion | A public connection in the developer portal | `/callback/notion` | `NOTION_CLIENT_ID`, `NOTION_CLIENT_SECRET` |
| ClickUp | An app under Settings, ClickUp API | `/callback/clickup` | `CLICKUP_CLIENT_ID`, `CLICKUP_CLIENT_SECRET` |
| Linear | An OAuth application under Settings, API | `/callback/linear` | `LINEAR_CLIENT_ID`, `LINEAR_CLIENT_SECRET` |
| GitHub | A GitHub App with Issues read and write, and expiring user tokens on | `/callback/github` | `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` |

At GitHub also install your app on the repositories it may read, from the app's own page: when a person reaches no repository, Mesa's link leads to Mesa's app and not to yours.

The callback is the address Mesa asks at. If a tool has another one registered, name it under `[vars]`, such as `GITHUB_CALLBACK = "https://mesa.larkfield.example/callback/github"`. The Broker's `/privacy` leads to Mesa's policy; if a tool wants a policy for your app, give it your own.

### Limits and plans

Without a line in `[vars]` each limit is the one Mesa's Broker has. Take a line out and deploy, and that limit is Mesa's again. Each is a whole number. One that does not read, or is over the most, stops the server: every address then answers with what is wrong, and Mesa shows it.

| Variable | What it limits | Without it | The most |
| --- | --- | --- | --- |
| `SHARE_MAX_KB` | The largest share | 500 | 1400: a row of the database holds 2 MB, and a share is stored a third larger |
| `SHARE_ADDRESS_DAY_UPLOADS` | Uploads from one network address in a day | 20 | 1000000 |
| `SHARE_ADDRESS_DAY_MB` | What one address uploads in a day | 10 | 9000 |
| `SHARE_EVERYONE_DAY_UPLOADS` | Uploads from everyone in a day | 1000 | 1000000 |
| `SHARE_EVERYONE_DAY_MB` | What everyone uploads in a day | 40 | 9000 |
| `SHARE_HELD_MB` | What is held at once | 400 | 9000: a database holds 10 GB on the paid plan |

MB here is a million characters as stored. **An office is often one network address**, so with many people raise the two `ADDRESS` limits first. An address can also upload 5 times in a minute, set by `SHARE_UPLOAD_LIMIT` in the same file.

Cloudflare's plans, read in its documents on 2026-12-22. Check them again before you pay:

| | Free | Paid, from $5 a month |
| --- | --- | --- |
| Requests | 100,000 a day, then they fail | 10 million a month, then $0.30 a million |
| Time for one request | 10 ms, enough for a share of 500 KB | 30 seconds |
| One database | 500 MB | 10 GB |
| Database storage | 5 GB in all | 5 GB, then $0.75 a GB each month |
| Database writes | 100,000 rows a day | 50 million rows a month, then $1.00 a million |

So `SHARE_MAX_KB` over 500 and `SHARE_HELD_MB` over 400 need the paid plan; the others work on both. Deploy again after you change the plan. On the paid plan nothing stops by itself at what is included, so set a spending limit or an alert at Cloudflare.

### What is different

- **Phone notifications do not arrive.** Apple takes them only with a key that never leaves Mesa's Broker. The phone itself pairs and works, and shows what happened when it is opened. A way to bring them is proposed in [ADR-0014](adr/0014-oauth-broker-and-keychain-tokens.md) and not built.
- **Shared sessions open in Mesa, not in a browser.** The page at mesaai.dev reads only Mesa's own store. It says that the share is gone, and to open the link in Mesa if it was shared through a company's own server. Mesa says so beside the link, so tell whoever you send it to.
- **Feedback and the anonymous install count** do not reach Mesa. To get feedback yourself, set `FEEDBACK_GITHUB_TOKEN` as a secret and `FEEDBACK_REPO` under `[vars]`, a private repository of yours.

### What has to be done again

On a Mac that used another Broker before, Mesa's or an older one of yours:

- **The phone:** unpair it, then pair it again, in Settings > Phone. Until then that page says that nothing reaches it.
- **Ticket tools:** connect each again. What was imported stays.
- **Shared sessions:** a link made before opens no more in Mesa on a Mac with the new server. Share the session again.

The page each person reads when the file arrives says the first two.

## A Broker on this Mac

`wrangler dev` reads the same `wrangler.toml`, so a sign-in there needs its callback in `apps/broker/.dev.vars`, such as `GITHUB_CALLBACK=http://localhost:8787/callback/github`.

## A rate rule in front: off

Cloudflare's free plan has one rate limiting rule for the domain at no cost. It counts one network address over 10 seconds and blocks it for 10. On that plan a rule matches by path and not by host, so it would cover the site as well as `broker.mesaai.dev`, and never the `workers.dev` address. The Broker has limits of its own on feedback, installs, pairings and shares, so the rule is off. If someone floods the new address: the domain's Security > Security rules > Create rule > Rate limiting rule, for example every path, 200 requests in 10 seconds, Block. Deleting it undoes it. Only the owner turns it on.

## Cost

A custom domain has no charge that Cloudflare names. Both addresses share the account's free 100,000 requests a day, past which requests fail and nothing is billed.
