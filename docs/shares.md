# Mesa's share store

Sealed shares (ADR-0041) live in the D1 database `mesa-shares`, reached only through the broker (`apps/broker`). The broker cannot read them. The numbers are in `apps/broker/src/shares-limits.ts`.

## Go live

Nothing here is deployed yet: until it is, `mesa share` says that Mesa's store is not open, and `mesa share --out` works. The Cloudflare account must be on **Workers Free**, which fails and never charges. Check that first (Workers & Pages > Plans); on Workers Paid, stop: ADR-0041 needs deciding again. Then, from `apps/broker`, in this order:

1. `pnpm exec wrangler d1 create mesa-shares`. It prints a database id.
2. In `wrangler.toml`, uncomment the `SHARES` database at the end and put that id in it.
3. `pnpm exec wrangler d1 migrations apply mesa-shares --remote`.
4. `openssl rand -hex 32 | pnpm exec wrangler secret put SHARES_ADDRESS_KEY`. Nobody needs to keep a copy.
5. `pnpm exec wrangler secret put SHARES_ADMIN_TOKEN`, a long random value kept in your password manager.
6. `pnpm run deploy`. Check at once that `/privacy` answers and `mesa phone status` still does.
7. Check the CPU at the size cap, below. If it is not inside 10 ms, set `SHARING=off`, lower `SHARE_MAX_BYTES` and core's `SEALED_MAX`, and deploy again.
8. Commit the `wrangler.toml` with the id, which is no secret.

### Then the page

The viewer is `site/s.html` (Mesa's store) and `site/b.html` (an own bucket) over `site/share/`. Cloudflare Pages publishes `site/` by itself on every push to `main` that touches it, so merging puts the page live. Do that only after the steps above, or links open a page that says the store cannot be reached. Then, with a share of an invented session:

1. Open its link. The conversation and the diff show. Change one character after the `#`: the page says the link does not open the session.
2. `curl -sI https://mesa-hq.pages.dev/s/AAAAAAAAAAAAAAAAAAAAAA` answers 200 with `content-security-policy`, `referrer-policy: no-referrer`, `x-content-type-options: nosniff` and `cache-control: no-cache, no-transform`.
3. The project has Web Analytics on, whose beacon Pages can put into the HTML by itself. With the page's developer tools open, check under Network that nothing goes to `cloudflareinsights.com`, and under Console that a beacon, if one was put in, is reported as blocked by the content security policy. If it was not blocked, turn Web Analytics off for the project before sending a link to anyone.
4. Press Report this page once and check that the issue arrives with the share's id and no key.

A deploy with an id that does not exist fails whole and leaves the running broker as it was. A deploy with the block still a comment works, with sharing `not_configured`.

### The CPU check

```sh
B=https://mesa-broker.guillecoto94.workers.dev
head -c 1000000 /dev/urandom > /tmp/cap.bin
pnpm exec wrangler tail --format json > /tmp/tail.json &   # leave it running; stop it at the end
curl -s -X POST --data-binary @/tmp/cap.bin "$B/shares?days=1"          # gives id and ownerToken
for i in $(seq 10); do curl -s -o /tmp/back.bin "$B/shares/<id>"; done
cmp /tmp/cap.bin /tmp/back.bin
curl -s -X PUT --data-binary @/tmp/cap.bin -H "authorization: Bearer <ownerToken>" "$B/shares/<id>?days=1"
curl -s -X DELETE -H "authorization: Bearer <ownerToken>" "$B/shares/<id>"
jq '{method: .event.request.method, outcome, cpuTime}' /tmp/tail.json
```

Every `outcome` must be `ok` (`exceededCpu` is the failure) and `cpuTime`, in milliseconds, under 10. `wrangler tail` shows the owner's own requests while it runs and keeps nothing.

## Run it

**How much is held** (a count and bytes, never what):

```sh
curl -s -H "authorization: Bearer <SHARES_ADMIN_TOKEN>" https://mesa-broker.guillecoto94.workers.dev/shares
```

**Turn sharing off.** Set the Worker variable `SHARING` to `off` in the Cloudflare dashboard. Uploads and views answer 503 before D1 is read, and sharers can still remove. `keep_vars` in `wrangler.toml` keeps it through a deploy.

**Remove one share**, on a report alone:

```sh
pnpm exec wrangler d1 execute mesa-shares --remote --command "DELETE FROM shares WHERE id = '<id>'"
```

A browser that opened it may show it for 5 more minutes, and D1's Time Travel holds the sealed text for 7 days.

## On this Mac

`wrangler.shares-local.toml` runs the share routes over a local D1. It has its own Worker name and no real id, and is never deployed.

```sh
pnpm exec wrangler d1 migrations apply mesa-shares --local -c wrangler.shares-local.toml
pnpm exec wrangler dev -c wrangler.shares-local.toml --port 8787
MESA_BROKER_URL=http://localhost:8787 mesa --profile <throwaway> share <session>
```

The page reads Mesa's real store, so serve a copy of the site that names the local one, from the repo's root, then open the share's link with `http://localhost:8788` in place of `https://mesa-hq.pages.dev`:

```sh
cp -R site /tmp/site-local
grep -rl mesa-broker.guillecoto94 /tmp/site-local | xargs sed -i '' 's#https://mesa-broker.guillecoto94.workers.dev#http://localhost:8787#g'
cd apps/broker && pnpm exec wrangler pages dev /tmp/site-local --port 8788 --compatibility-date 2026-09-01
```
