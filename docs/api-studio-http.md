# API Studio HTTP exchanges (#1886)

This checkpoint extends #1898 and #1900. Keep the tracker open for the gaps below.
The CLI takes the send envelope on stdin with `mesa api send --json`. Use a distinct
`attempt` for each send. Pipe `{"cancel":"that-attempt-id"}` to the same command in
the same profile to request cancellation. Only a completed response confirms an
HTTP result. Reconcile an uncertain write with the server before another Send.

## Coverage and limits

| Area | Available | Remaining or unsupported |
| --- | --- | --- |
| Inheritance | A request with `auth: "inherit"` takes the closest folder rule, then collection (empty key). A rule of `"none"` stops lookup. Removing the rule restores inheritance. A missing rule, unknown scheme or blocked import fails before curl. | No automatic migration of previously removed folder rules. No auth controls authorization only. Explicit cookies and query values remain independent. |
| API key, Bearer, Basic | Header API key, Bearer token, Basic login or pre-encoded header. Request overrides are independent of parent rules. | No dedicated API key query editor. Treat ordinary query values as public. |
| Digest, NTLM, AWS Signature V4 | curl handles the handshake or signing with one-send inputs. AWS accepts a session token. | Depends on installed curl. No provider or temporary credential acquisition. Challenge handshakes may use multiple wire requests. |
| JWT, OAuth 2 | Send an existing access token as Bearer. | No JWT generation, OAuth grants, callback, PKCE, expiry management, refresh or flow cancellation. |
| OAuth 1, Hawk, Akamai EdgeGrid, ASAP | Only a complete externally prepared header can be supplied manually. | No native signing or negotiation. A precomputed signature may be invalid after a redirect. |
| Origin and machine | Desktop HTTP sends are local only. Confirm the resolved origin for private inputs. Cross-origin redirects stop. Cookie selection checks the path on each hop. Compare uses a digest of the normalized origin, excluding paths and queries. | No remote HTTP execution, cross-origin allow list, persistent cookie jar, domain sharing or proxy bypass list. Origin digests are stable and can reveal equality. |
| Request and connection | Auto, HTTP/1.1 or HTTP/2 preference, negotiated protocol, TLS verification and version, HTTPS via HTTP proxy, private CA, client certificate, timeouts, compression, same-origin redirects and method controls. A rewrite to GET removes the body and its content headers. | No persistent certificate manager. Uploads and expanded raw bodies are bounded at 1 MiB. No native verification of proxy, TLS, certificates or negotiated auth in this checkpoint. |
| Privacy | curl gets configuration on stdin. Response masking includes sensitive redirect query values and intermediate Set-Cookie values. History holds masked captures in memory. | Masking cannot identify arbitrary secrets in free text, transformed echoes or mislabelled fields. Use invented data for validation. No universal leak guarantee. |
| Bodies and streams | Pretty, raw, JSON preview, search, captured SSE events, NDJSON lines and JSON sequence records. Stream view shows up to 500 records. On curl timeout, terminated records may appear in `error.details.partial` with checks skipped. JSON sequences require a following record separator for a partial capture. | No incremental HTTP display during a send. Cancellation discards partial bytes. Unsafe streams are masked as a whole. Invalid UTF-8, NUL or octet-stream bodies are withheld. No binary viewer, JSONPath, XPath or sandboxed visualization. Responses over 4 MiB fail. |
| Cancellation and history | An unconfirmed cancel can be requested again. No automatic write replay. Console, timing, headers, cookies, comparison, ten recent attempts plus up to ten pins, clear all. | No durable examples, configurable retention or full request diff. Comparison stays within one request and environment. No guarantee a server stopped processing. |

## Regression evidence

The shared fake desktop bridge passed two cases in `editor/response/exchangeReplay.test.tsx`
with Vitest and the filter `exchange replay (keeps the pinned|keeps timed out)`.
They cover two explicit sends (422 then 201), origin change, pin and purge,
a folder overriding Basic with No auth, two multiline stream records, an
unconfirmed Cancel followed by a confirmed request to cancel the same attempt,
and an unknown write outcome. No live server was involved.

The CLI fixture `api_exchange_replay` adds a fake curl timeout, binary input,
a 303 with reflected secrets and path-restricted cookies, an indirect private
binding, a nested No auth override and an unknown scheme. It awaits CI.
Run from the repository root and check nonzero test counts.

```sh
(cd rust && cargo test -p mesa-cli --test app api_exchange_replay)
pnpm exec vitest run apps/desktop/src/features/api -t "exchange replay"
```

Still required on the integrated revision: exercise the packaged app against two
isolated loopback origins, count the two explicit writes, inspect the frozen 422
after editing, cancel a slow write, disconnect and confirm no fallback. Verify
pin eviction, reload and purge, certificate failures and provider-specific peers.
