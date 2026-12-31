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
| API key, Bearer, Basic | An API key in a header or a query parameter, Bearer token, Basic login or pre-encoded header. The request saves `{{name}}` in place of a token or key. Request overrides are independent of parent rules. | A folder or collection rule puts an API key in a header only. |
| Digest, NTLM, AWS Signature V4 | curl handles the handshake or signing with one-send inputs. NTLM takes a domain. AWS accepts a session token and can sign the URL instead (`"query":true`). | Depends on installed curl. No manual Digest challenge values or NTLM workstation. Challenge handshakes may use multiple wire requests. |
| JWT, OAuth 2 | A JWT signed from your payload and headers with HS, RS, PS (256, 384, 512), ES256 or ES384, in the header or a query parameter. An OAuth 2 token with its header prefix or in the URL. `mesa api token` gets one, below. | No ES512, implicit grant or stored grants. The type is saved with the request, its options are not. |
| OAuth 1, Hawk, Akamai EdgeGrid, ASAP | Mesa signs each send, bodies included. OAuth 1 takes HMAC-SHA1, 256 and 512, RSA-SHA256 and 512 or PLAINTEXT, a body hash, and the header, URL or form body. Hawk takes SHA-256 or SHA-1 and a payload hash. EdgeGrid signs chosen headers. ASAP takes RS, PS and ES keys and more claims. | No RSA-SHA1. A file or multipart body cannot be hashed. A signature may be invalid after a redirect. No provider was contacted. |
| Origin and machine | Desktop HTTP sends are local only. Confirm the resolved origin for private inputs. Cross-origin redirects stop. **Manage cookies** keeps what a server sets and returns it only to that exact host, by path, `Secure` and expiry, in a file sealed per profile and workspace. Compare uses a digest of the normalized origin, excluding paths and queries. | No remote HTTP execution, cross-origin allow list, cookies shared across a domain or proxy bypass list. Origin digests are stable and can reveal equality. |
| Request and connection | Auto, HTTP/1.1 or HTTP/2 preference, negotiated protocol, TLS verification and version, HTTPS via HTTP proxy, private CA, client certificate, a Unix domain socket on This Mac, timeouts, compression, same-origin redirects and method controls. **Cookies and certificates** keeps the CA and client certificate paths of an origin, so a send need not name them. A rewrite to GET removes the body and its content headers. | Only paths are kept, the files stay where they are. No PKCS#12 or passphrases. Uploads and expanded raw bodies are bounded at 1 MiB. |
| Privacy | curl gets configuration on stdin. Response masking includes sensitive redirect query values and intermediate Set-Cookie values. History holds masked captures in memory. | Masking cannot identify arbitrary secrets in free text, transformed echoes or mislabelled fields. Use invented data for validation. No universal leak guarantee. |
| Bodies and streams | Pretty, raw, JSON preview, search, a JSONPath or XPath 1.0 filter, captured SSE events, NDJSON lines and JSON sequence records. Stream view shows up to 500 records. On curl timeout, terminated records may appear in `error.details.partial` with checks skipped. JSON sequences require a following record separator for a partial capture. | A filter shows up to 500 matches and refuses XML with a DTD. No incremental HTTP display during a send. Cancellation discards partial bytes. Unsafe streams are masked as a whole. Invalid UTF-8, NUL or octet-stream bodies are withheld. No binary viewer or sandboxed visualization. Responses over 4 MiB fail. |
| Cancellation and history | An unconfirmed cancel can be requested again. No automatic write replay. Console, timing, headers, cookies, comparison, ten recent attempts plus up to ten pins, clear all. **Save as example** keeps a masked response with its request, up to 20 of 1 MiB each. | No configurable retention or full request diff. Comparison stays within one request and environment. No guarantee a server stopped processing. |

## Authorization values

The Authorization tab saves what you type for the origin the request resolved to when you typed it, and Send uses it without asking. If the environment or the URL then leads elsewhere, typed secrets are not sent and the tab says which address they are for. Variables you named come along, and you confirm them once for the new address.

Type `{{` in the URL, parameters, headers, body, authorization or a protocol client's fields to list the variables. A masked field shows a variable's name and hides everything else. A name without a value is marked in red. In a token or API key field, the variable you pick is written into the request.

A variable that holds a credential, by its name or because a request sends it as one, keeps its value too. These values and the typed ones are in `api-secrets.json` in the profile, encrypted with a key in your Keychain. The library file has the variables blank, and no export, share or response history holds the values. `mesa api list --secrets` and `mesa api save --secrets` read and write them with the library, and `mesa api secrets --json` reads `{"workspace":"<id>"}` on stdin and returns what was typed in Authorization, or changes it with `"set"`. All three refuse an agent. Without `--secrets`, a save refuses a credential in a variable and leaves the kept ones as they are.

`mesa api token --json` reads a grant on stdin and prints the token without keeping it:

```json
{"grant":"authorizationCode","authorizeUrl":"https://id.example/authorize","tokenUrl":"https://id.example/token","clientId":"reef","callback":"http://127.0.0.1:8976/callback","pkce":true,"scope":"read"}
```

The grants are `authorizationCode`, `clientCredentials`, `password` and `refreshToken`. The first opens your browser and waits up to five minutes for it to come back to `/callback` on a port of this Mac, which the provider must allow. `clientInBody` sends the client's secret in the body instead of a Basic header. Both URLs need HTTPS, or HTTP on a loopback IP.

## Kept cookies and certificates

`mesa api jar --json` reads `{"workspace":"<id>","action":"list"}` on stdin. The other actions are `removeCookie`, `clearCookies` and `setCertificates`. It names each cookie and never shows a value. `mesa api send` uses the jar when the envelope has `"jar":"<workspace id>"` and the request's settings ask for cookies or a certificate. Request values win over kept ones. Of two kept cookies with one name, the one with the closest path is sent, and cookies past 8 KiB stay out. A cookie the server deletes on the way is not sent to the redirect target. A collection run has cookies of its own instead (ADR-0064). The jar is `api-jar.json` in the profile, sealed with the profile's key. If it cannot be written, the response still returns with `cookiesNotKept`.

## Filter a response

`mesa api filter --json` reads `{"query":"$.items[?@.open].id","body":"..."}` and answers with the kind, the count and up to 500 matches. A query that starts with `$` is JSONPath ([RFC 9535](https://www.rfc-editor.org/rfc/rfc9535)). Any other is XPath 1.0, with the prefixes the root element declares.

## Mock server

`mesa api mock` answers on a loopback port with the saved examples of the requests it is given, until it is stopped. After `{"type":"ready"}` it reads one line, `{"requests":[...],"port":0,"condition":{}}`, and prints its address and one line per call. An example must have the method and path of the call. Query, body, headers and literal path parts then decide between several. `x-mock-response-name` and `x-mock-response-code` choose one, as in Postman.

A condition makes calls fail on purpose: `delayMs`, `status`, `malformed` (half the body), `disconnect` or `limit` (429 after that many calls). Send `{"condition":{...}}` or `{"reset":{}}` as a later line to change it while it runs.

For an answer that depends on the call, add `"handler":"node handler.mjs"` to the first line, or fill in **Handler command** in the app. Mesa starts your program without a shell or your environment variables and writes one line per call to its input:

```json
{"method":"POST","path":"/ships","query":{"dock":"4"},"headers":{"content-type":"application/json"},"body":"{\"name\":\"Kelp\"}"}
```

It prints one line back, `{"status":201,"headers":{"X-Tide":"high"},"body":{"id":7}}`, or `null` to leave the call to the saved examples, which a mock with a handler can do without. A text body is sent as it is and anything else as JSON. No answer within 10 seconds gives 504, and a line that is not an answer gives 502 and starts the program again. Conditions still apply, and `reset` starts the program again. It has your own rights on this Mac. Mesa never saves the command.

```js
import { createInterface } from 'node:readline';
const ships = [];
for await (const line of createInterface({ input: process.stdin })) {
  const { method, path, body } = JSON.parse(line);
  if (path !== '/ships') console.log('null');
  else if (method === 'POST') console.log(JSON.stringify({ status: 201, body: ships.at(ships.push(JSON.parse(body)) - 1) }));
  else console.log(JSON.stringify({ body: ships }));
}
```

In the app, the server keeps running while you use the rest of Mesa. It is for one person on this Mac: it has no address other machines can reach.

## Capture traffic

`mesa api capture` passes calls from this Mac to one approved origin for 1 to 60 minutes. It reads `{"origin":"https://api.example","minutes":10,"port":0}` after `ready`. Point the client at the printed address in place of the origin, or use it as a plain HTTP proxy for an http origin. Any other destination gets 403 and is only counted. Each exchange is printed as a request with an example. Credentials become variables and response secrets are masked, and nothing is saved until you add it to a collection.

### A browser test from what was captured

Open your app in a browser at the capture address, then add the calls to a collection. **Save browser test**, or `mesa api browser-test < collection.json > app.spec.ts`, writes a Playwright test. It opens each captured page again and expects the same JSON calls with the same statuses and top-level fields. Values are never written into it. Calls made after a click are listed as comments, as a capture does not see the click. Mesa writes the file and never runs it. `BASE_URL` chooses the app under test.

On 2026-12-30 headless Chromium opened an invented app through a real capture. Playwright 1.66.1 passed the written test against the same app, and failed it with the missing field named after the app renamed one.

### Limits

It does not intercept HTTPS made for another address, install a certificate, change the Mac's proxy settings or follow WebSockets.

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

## Evidence for #1882

`cargo test -p mesa-cli --test app app_protocol::` covers the jar, filter, mock and capture with the built CLI, real loopback sockets and curl. `local/localServers.test.tsx` covers their screens and saved examples with simulated Mesa answers.
