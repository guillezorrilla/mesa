# Mesa's share store

Sealed shares (ADR-0041) live in the D1 database `mesa-shares`, reached only through the broker (`apps/broker`). The broker cannot read them. The numbers are in `apps/broker/src/shares-limits.ts`.

## Go live

Done on 2026-12-21, on Workers Free; these are the steps to do it again on another account. The Cloudflare account must be on **Workers Free**, which fails and never charges. Check that first (Workers & Pages > Plans); on Workers Paid, stop: ADR-0041 needs deciding again. Then, from `apps/broker`, in this order:

1. `pnpm exec wrangler d1 create mesa-shares`. It prints a database id.
2. In `wrangler.toml`, put that id in the `SHARES` database at the end.
3. `pnpm exec wrangler d1 migrations apply mesa-shares --remote`.
4. `openssl rand -hex 32 | pnpm exec wrangler secret put SHARES_ADDRESS_KEY`. Nobody needs to keep a copy.
5. `pnpm exec wrangler secret put SHARES_ADMIN_TOKEN`, a long random value kept in your password manager.
6. `pnpm run deploy`. Check at once that `/privacy` answers and `mesa phone status` still does.
7. Check the CPU at the size cap, below. If it is not inside 10 ms, set `SHARING=off`, lower `SHARE_MAX_BYTES` and core's `SEALED_MAX`, and deploy again.
8. Commit the `wrangler.toml` with the id, which is no secret.

### Then the page

The viewer is `site/s.html` (Mesa's store) and `site/b.html` (an own bucket) over `site/share/`. Cloudflare Pages publishes `site/` by itself on every push to `main` that touches it, so merging puts the page live. Do that only after the steps above, or links open a page that says the store cannot be reached. Then, with a share of an invented session:

1. Open its link. The conversation and the diff show. Change one character after the `#`: the page says the link does not open the session.
2. `curl -sI https://mesaai.dev/s/AAAAAAAAAAAAAAAAAAAAAA`, and the same at `https://mesa-hq.pages.dev`, answers 200 with `content-security-policy`, `referrer-policy: no-referrer`, `x-content-type-options: nosniff` and `cache-control: no-cache, no-transform`.
3. The project has Web Analytics on, whose beacon Pages can put into the HTML by itself. With the page's developer tools open, check under Network that nothing goes to `cloudflareinsights.com`, and under Console that a beacon, if one was put in, is reported as blocked by the content security policy. If it was not blocked, turn Web Analytics off for the project before sending a link to anyone.
4. Press Report this page once and check that the issue arrives with the share's id and no key.

### The site's two addresses

`https://mesaai.dev` and `https://mesa-hq.pages.dev` are one Pages project and serve the same files (#1557). New links have the first. The second must stay: links that were sent have it, and so do the browser rules of buckets set up before. `SITES` in `rust/mesa-core/src/sessions/share/link.rs` owns the two, and a test holds every copy to it.

Change an address in this order, so that no link breaks between two steps:

1. Connect the new address to the Pages project. It serves the site and changes nothing else.
2. Deploy the Broker that lets both addresses read a share (`pnpm -C apps/broker run deploy`). Check each: `curl -s -o /dev/null -D - -H 'origin: https://mesaai.dev' <Broker>/shares/AAAAAAAAAAAAAAAAAAAAAA` answers 404 with `access-control-allow-origin: https://mesaai.dev`, and the same for the other.
3. Merge the site. Links with the old address work with the Broker of before and after. One with the new address opens only once step 2 is done, so nobody makes one earlier, a build from `main` included.
4. Release the app. Only now does it make links with the new address.

**A bucket set up before** lets only `https://mesa-hq.pages.dev` read it. A new link into it opens at mesaai.dev, finds the bucket closed to that page, and goes on at the old address by itself, with the same link. If the bucket does not answer there either, the page offers mesaai.dev again. So the old address must serve `/b` itself: a redirect from it would go round. To open it at mesaai.dev, add that origin to the bucket's browser rule; `mesa share store test` passes with either. At Backblaze B2 the console's rule takes one origin, and Mesa gives it `https://mesaai.dev`.

**An older Mesa** reads no link with the new address. The page gives the app's own form of the link, `mesa://share/...`, which has no address in it, and says to update a Mesa that cannot open shared sessions.

A deploy with an id that does not exist fails whole and leaves the running broker as it was. A deploy with the block still a comment works, with sharing `not_configured`.

### The CPU check

```sh
B=https://mesa-broker.guillecoto94.workers.dev
head -c 500000 /dev/urandom > /tmp/cap.bin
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

The page says it is gone at once. D1's Time Travel holds the sealed text for 7 days.

## On this Mac

`wrangler.shares-local.toml` runs the share routes over a local D1. It has its own Worker name and no real id, and is never deployed.

```sh
pnpm exec wrangler d1 migrations apply mesa-shares --local -c wrangler.shares-local.toml
pnpm exec wrangler dev -c wrangler.shares-local.toml --port 8787
MESA_BROKER_URL=http://localhost:8787 mesa --profile <throwaway> share <session>
```

The page reads Mesa's real store, so serve a copy of the site that names the local one, from the repo's root, then open the share's link with `http://localhost:8788` in place of `https://mesaai.dev`:

```sh
cp -R site /tmp/site-local
grep -rl mesa-broker.guillecoto94 /tmp/site-local | xargs sed -i '' 's#https://mesa-broker.guillecoto94.workers.dev#http://localhost:8787#g'
cd apps/broker && pnpm exec wrangler pages dev /tmp/site-local --port 8788 --compatibility-date 2026-09-01
```
