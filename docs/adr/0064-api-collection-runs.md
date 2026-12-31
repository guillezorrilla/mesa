# ADR-0064: API Studio translates a bounded subset of Postman events

Status: accepted
Date: 2026-12-29, amended 2026-12-30 (#1882): wider assertion grammar, captures that last for the run, private values for one origin, NDJSON, reports, repeated steps and load runs. Amended again 2026-12-30: comparisons, lengths, `not`, and literal or generated pre-request values. Amended 2026-12-31: next and skipped requests, more of the everyday assertions, patterns, JSON Schema and three more packages

## Context

Issue #1891 needs the same ordered HTTP exchanges and assertions on the desktop and in user-run CI. A collection may come from someone else. The desktop can call Mesa commands and the CLI can reach the profile. Neither is an isolation boundary for imported code. Silently dropping a setup or test hook can change a request or turn a failure into a pass.

## Decision

Imports translate a closed set of Postman 2.1 events to typed Rust operations. Mesa never evaluates JavaScript. It never retains source, test titles, package arguments or markup. A request inherits events from the collection, nested folders, item and request, in that order. The importer must recognize each complete enabled event. If any part is unsupported, it discards all partial conversions for that request and records a reason.

Rust checks every selected request before starting curl. A blocked request stops the entire selection, including earlier steps. The CLI identifies the item by JSON pointer into the submitted collection. Desktop shows the local folder and request name. A single send refuses runner-only operations. Status and response-time assertions become ordinary editable checks. Reimport earlier collections to pick up events discarded by older versions.

| Capability | Desktop and local or user-run CI |
| --- | --- |
| Status, headers, elapsed time, JSON presence, type and equality | Shared API Studio checks in saved order |
| HTTP application tests | CSV, JSON, NDJSON or Excel rows, or the saved rows of a data request, scalar captures, bail, cancellation, time limit, repeated steps |
| Pre-request hooks | One dataset column mapped to a variable, and up to 16 literal or generated values (a UUID, the time) for this run |
| Next and skipped requests | `setNextRequest` and `skipRequest`, always or under one condition, as typed rules checked before the first send. At most 1000 requests a run |
| Post-response hooks | Up to 32 assertions, named scalar captures, one status view and bounded completion waits |
| Packages | Built-in equivalents of single calls: `lodash.get`, `uuid.v4`, `tv4.validate` and the time from `moment`. No package installation or package code |
| Async completion | A done callback immediately or after a constant delay. No event loop, promises or extra network calls |
| Visualizers | One fixed status template rendered as a native Mesa badge. No HTML, custom templates or browser scripts |

### Accepted examples

The following invented Postman event lines illustrate the grammar. The first line belongs to a prerequest event. The other lines belong to a test event.

```js
pm.variables.set('ship', pm.iterationData.get('item'));
pm.test('created', function(done) { pm.response.to.have.status(201); setTimeout(done, 5); });
const _ = require('lodash');
pm.collectionVariables.set('orderId', _.get(pm.response.json(), 'data.id'));
pm.visualizer.set('{{status}}', {status: pm.response.code});
```

The importer also accepts a direct dotted response lookup, `pm.variables.set('orderId', pm.response.json().data.id)`, and a status assertion using `pm.expect(pm.response.code).to.equal(201)`. Tests may use an arrow function. An event's `script.exec` may be one string or an array of source lines. Separate statements with semicolons. A test can group multiple assertions before its optional completion callback. Each assertion yields a separate outcome, in order. For example:

```js
pm.test('read', () => {
  pm.response.to.have.status(200);
  pm.expect(pm.response.responseTime).to.be.below(500);
});
```

Mesa measures the exchange in integer milliseconds, excluding callback delays. The example becomes a 499 ms inclusive limit. The translator accepts `below(2..65535)` and `at.most(1..65535)` with one decimal integer literal. Unsupported syntax, missing completion, unrecognized packages and incompatible visualizers block the request. Disabled events are ignored.

### Assertion grammar

The translator reads the common shapes below. Comments, optional semicolons, `const`, `let` and `var` names for the parsed body, bracket paths such as `body.tags[0]` and arrow functions without braces are accepted. Anything else blocks the request.

| Postman | Mesa |
| --- | --- |
| `pm.response.to.have.status(201)`, `pm.expect(pm.response.code).to.eql(201)` | Status equals |
| `.to.be.oneOf([200, 201])` on the status, `pm.response.to.be.success`, `ok`, `clientError` and the other named classes | Status is one of codes or classes |
| `pm.expect(pm.response.text()).to.include('x')` | Body contains text, case-sensitive |
| `pm.response.to.have.header('X')`, `pm.response.headers.get('X')` compared with text, or `.to.include('json')` on it | Header check |
| `pm.response.to.have.status('Created')` | Status equals the code of that name. HTTP/2 sends no name, so a server's own wording is not compared |
| `eql`, `equal` or `property('k', value)` on a body path, with a string, number, boolean or null | JSON value |
| `.to.include('x')` on a body path | JSON value contains: part of a string, or an equal item of an array |
| `.to.be.an('array')` and the other JSON types | JSON type |
| `.to.have.property('k')`, `.to.not.be.undefined`, `.to.exist` | JSON contains path |
| `above`, `below`, `at.least` and `at.most` with a number, on a body path or its `length`, `lengthOf(n)`, `within(1, 5)`, `closeTo(7, 1)` in whole numbers, `empty` and `.that.is.not.empty` | JSON number compares |
| `.to.not.` before any of the other body checks | Does not pass. It also fails when the value is missing or the body is not JSON, where Postman would throw |
| `pm.test.skip(...)` | Nothing |
| `pm.variables.set('id', pm.variables.replaceIn('{{$guid}}'))`, `new Date().toISOString()`, `Math.floor(Date.now() / 1000)` in a pre-request event | A new value for each request |
| `.to.match(/^ship-\d+$/i)` on a body path or a header | JSON text or header matches a pattern |
| `pm.response.to.have.jsonSchema(schema)`, `pm.expect(body).to.have.jsonSchema(schema)`, `tv4.validate(body, schema)` expected to be true, with the schema written out in the script | JSON matches schema |
| `_.get(body, 'a.b')` as the value of an assertion without `not` | The check of that path |
| `uuid.v4()`, `moment().toISOString()`, `moment().unix()` in a pre-request event, after `require` | A new value for each request |
| `tests['name'] = responseCode.code === 200` | The matching check |
| `pm.environment.set`, `pm.collectionVariables.set`, `pm.globals.set`, `pm.variables.set` from a body path | A capture for the rest of the run |
| `console.log` with plain arguments | Nothing |

Still blocked, each for a reason:

- A pattern with lookaround, back references, hex or named escapes, text outside ASCII or a flag other than `i`, and one on the raw body text.
- A schema with a keyword outside the [list below](#patterns-and-schemas), one built by code, and the opposite of a schema check.
- `pm.sendRequest`: a call that appears nowhere in the reviewed list. Add it as a request of the collection.
- `pm.require` and packages or calls other than those above: code of a third party.
- Assertions or captures under a condition, and loops: a check that did not run would look like one that passed.
- A comparison after `not`, a comparison with a sensitive field, and a test that asserts nothing, as it would always pass.

### Patterns and schemas

`match` was blocked at first, as JavaScript's patterns differ from other engines and a pattern from someone else can take unbounded time. Both reasons now have an answer. Mesa rewrites a closed ASCII subset, character class by character class, for the Rust `regex` engine, which never backtracks. `$` stays the end of the text, `\d`, `\w` and `\b` stay ASCII, `\s` is JavaScript's own list and a character outside the basic plane counts as two. A pattern has at most 256 bytes and 1 MiB compiled. What the two engines could read differently is refused. A value that is not text fails, where JavaScript would turn it into text first.

A schema is read as data, never run. It may use `type`, `required`, `properties`, `additionalProperties`, `items`, `minItems`, `maxItems`, `enum`, `minimum`, `maximum`, `minLength`, `maxLength` and `pattern`. Any other keyword that would check something is refused, so nothing passes that a full validator would fail. The Kafka client checks records with the same code.

### Next and skipped requests

```js
if (pm.variables.get('tide') === 'low') { pm.execution.skipRequest(); }
if (body.state === 'waiting') { pm.execution.setNextRequest('Poll'); } else { pm.execution.setNextRequest(null); }
```

The first line belongs to a pre-request event. A skip reads one variable: whether it is set, or whether it equals a text. The second reads the response: its status, a header, or a JSON value. `postman.setNextRequest` is the same rule. They are saved on the request as `skips` and `jumps` and shown beside it in the runner.

- A next request is found by its Postman ID or its name among the selected requests. One that is absent, or whose name two requests share, refuses the run before the first send.
- The last rule that holds wins. `null` ends the row and the next data row begins.
- A condition a script could not have compared, such as on a body that is not JSON, fails the step with `condition`.
- The report lists every request once per send. One left out or passed over has `"skipped": true`, never a pass of its own in JUnit.
- A run ends as failed with `limit` after 1000 sent or skipped requests, so a loop of requests ends.
- A private value, captured or from `once`, cannot decide a skip, as the report would show what it is.
- A repeated failed step keeps its skip rules and follows no next request. Load runs follow both for each user.
- An order that Postman would run another way blocks the request: a next request after an assertion of the same test or script, which would have ended there, a value set after a skip, and a skip that reads a data column set in the same script.

### Isolation and limits

Only the configured HTTP request can reach the network. Hooks have no process, file, environment, clock, profile, UI or transport interface. The run reads mapped inputs only from the current data row. Mapped values cannot choose a different origin. Captures are read after checks pass. A named capture lasts for the rest of the run, across rows, and overrides a saved variable of its name, as in Postman. When the request that supplies it fails, later uses fail too and nothing stale is sent. A capture that Mesa would mask, or that fills a credential header, returns only to the origin that gave it. It never enters the report. Nothing writes back to the collection or environment. Select trusted destinations and datasets, since a request can transmit a mapped value to its configured server.

Reimport a collection to translate direct JSON comparisons such as `pm.expect(pm.response.json().flags.enabled).to.eql(true)` into editable JSON equality checks. Both `equal` and `eql` accept literal `true`, `false` and `null` on ordinary dotted fields. Missing fields fail even for null. Sensitive paths, array indexing, computed expressions, coercion and other literals remain unsupported and block the run before sending. Mesa never evaluates the script.

The import budget includes inherited operations. Each scope accepts up to 16 events, each with up to 128 lines and 8 KiB. Identifiers are bounded and reject sensitive names. Rust validates the typed mappings again on save and run, including hand-written plans. An inherited request may wait a total of 1000 ms after a response. Each wait checks cancellation and the run deadline at most 10 ms apart. Cancellation cannot undo a completed write. The report exposes status and wait time, never template text or mapped values.

Any future general script runtime needs a separate decision covering process isolation, explicit capabilities, package provenance, CPU and memory limits, asynchronous completion, cancellation and safe rendering.

## Run contract

Pipe JSON to `mesa api run --json`. Supply a Mesa `collection` object from `api list` or an import preview. All other fields are optional. This example assembles a plan from an invented local collection file using jq.

```sh
jq '{collection: ., folder: "Fleet", runId: "fixture-1", bail: true,
     dataset: {format: "csv", text: "ship\none\ntwo\n"}}' collection.json |
  mesa api run --json
```

- A folder includes descendants. Default order is the collection array. An explicit `order` lists every selected request ID once. Each row runs in that order. Without data there is one iteration.
- To run a subset, replace `order` with `"selection": ["start-id", "finish-id"]`, using IDs from the same collection. This list sets both membership and execution order. Null, empty, duplicate, unknown or out-of-folder selections and supplying both lists are invalid. Only selected items undergo execution preflight. The complete input must still decode as a Mesa plan.
- Enabled `variables` pairs override collection variables. Dataset columns override both. JSON dataset text is an array of objects with scalar string, boolean or number values, or the `rows` event of a data request. A run repeats those saved rows without the database, and refuses them when they were cut, masked or hold NULL. `xlsx` takes a workbook in base64 and reads its first visible sheet: formulas give the value Excel saved, numbers lose their display format, and a date or error cell is refused. Use trusted data because variables can set destinations.
- `captures` maps request IDs to JSON pointers. A successful step can provide a scalar of up to 64 KiB as `{{previous}}` to the next step in that row. The capture cannot change its origin. It is cleared on failure and at row boundaries.
- `once` holds private variables and `connection` holds sign-in, cookies, proxy, certificate or socket material, both for `connection.origin` only. Mesa checks before the first send that every request needing them goes to that origin, that sign-in values are usable and that each request resolves, and refuses the run otherwise. They are not saved or reported. A run starts without cookies. Requests with **Manage cookies** on keep what a server sets for the later steps of that run, and nothing is read from or added to the workspace's jar, so a run gives the same result again. Kept certificates are not used either: name the files in `connection`.
- `retry` sends chosen steps again: `[{"row":2,"requestIndex":1}]`, as an earlier report of the same plan names them. Mesa adds the earlier steps of that row whose captures they read, and sends nothing else.
- `load` repeats the selection from 1 to 20 `users` for up to 60 seconds (`durationMs`), against localhost or a loopback IP only. Each user has its own captures. `maxFailedPercent` (0 by default) and `maxP95Ms` decide the result. The report has `load` with counts, throughput, percentiles by nearest rank, failures by kind and requests still `unfinished` at the end, and no steps. The run fails when one of those had waited longer than `maxP95Ms`, or without it longer than twice the slowest answer and at least a second.
- File and multipart drafts require an individual send so the user can confirm the files. A redacted value cannot be chained through `previous`.
- The runner accepts up to 8 MiB of UTF-8 for the whole plan including JSON escaping, 128 columns, 1,000 steps total and `timeoutMs` up to 300000 (default). Per-request timeouts and transport size limits still apply. A failure stops the run when `bail` is true. HTTP status is an assertion only when configured.
- Supply a unique `runId` of 1 to 64 letters, digits or hyphens for cancellation. From the same profile, pipe `{"runId":"fixture-1"}` to `mesa api cancel --json`. Mesa reserves the ID after parsing the plan, before decoding rows. Cancellation stops the active curl and later requests. The deadline includes per-row preflight. Stopping there yields an empty step list. Stopping after an HTTP response keeps its status, timing and completed check outcomes, marks the step failed and omits the capture and completed wait time. It cannot undo an exchange already sent.
- A valid run returns a report in `data`, including failures. Exit codes are 0 for passing, 1 for failed or bailed, 2 for invalid or unsupported input, 9 for the run timeout and 130 for cancellation. Rows start at 1. Each `requestIndex` starts at 0 in the original collection. Reports omit names, IDs, URLs, payloads, headers, variables, pointer text, raw transport errors and script source.

## Desktop selection and export

Open Collection runner from the library while editing a request, or Run collection from the collection overview. Review the active environment, choose a folder, untick unwanted requests and move the rest into order. Data accepts pasted rows or a UTF-8 CSV or JSON file. Run selection sends real HTTP requests from this Mac.

The desktop submits only checked requests, in original collection order, with a separate `order` list. It translates indexes back to the collection snapshot taken when the dialog opened. For CLI parity, use that original collection with `selection` in the same sequence, the same enabled variables, data, captures, bail rule and timeout. Results shows local names and folders. Export sanitized JSON downloads `api-run-report.json` with the same content as Copy and the CLI's `.data` object, excluding local labels. The last completed report remains available if a later plan is rejected. Timing and time-dependent outcomes may differ between runs.

## Consuming results on a private runner or in CI

Use the same local binary and a dedicated profile in each job. Keep the plan and dataset private. This shell example saves only the report and preserves the CLI exit status even when the job uses `set -e`. A rejected plan has no report.

```sh
code=0
result=$(mesa api run --json < plan.json) || code=$?
printf '%s\n' "$result" | jq -e 'select(.ok == true) | .data' > report.json || {
  if [ "$code" -eq 0 ]; then exit 2; fi
  exit "$code"
}
exit "$code"
```

`mesa api report junit` and `mesa api report html` turn that `report.json` on stdin into a file for the CI server. Steps that did not run are listed as skipped. Names stay out, as in the JSON.

[docs/examples/api-ci/run.sh](../examples/api-ci/run.sh) is a whole job to copy: it imports a Postman collection, runs it against a service, writes the JUnit file and fails when a check does. Mesa's own CI runs it as written with a release build.

The report contains no browser interactions, user-interface assertions or hosted job history. A private runner must supply its own job scheduling, network access and artifact retention. HTTP timing depends on the host and network.

## Evidence

The CLI cases `api_collection_run` and `api_collection_run_hooks` use a fixture home and a fake curl. The hooks case checks inherited mappings, grouped timing limits, unavailable packages, unsupported templates, completion deadlines, interrupted reports and cancellation. The desktop case `collection run` uses the shared test bridge. The CLI and desktop tests share `selectedRun.json` for two rows in index order 2, 1 with a skipped script and an HTTP 422 on row two against an expected 200. The CLI comparison allows only elapsed time to vary. The desktop bridge simulates the compact response and checks the download payload. The hook timeout cases share `hookTimeout.json`. These are isolated fixtures. The example job above is the evidence for a real CI server. A script runtime is outside this evidence.

The cases in `app_api_postman.rs` cover import fidelity, each accepted assertion with a false twin, blocked syntax, sign-in and token reuse, refusal at another origin, NDJSON, both report formats, repeated steps and load limits.

On 2026-12-30 one invented collection ran against the same loopback server in Postman CLI 1.75.0 (signed out) and in Mesa. It had Basic sign-in, a token captured into inherited Bearer auth, a path variable, a form body, a GraphQL body and one failing request. Both passed four requests, failed the same one and exited 1. The server received the same methods, paths, credentials and bodies, except that Mesa encodes a form space as `+` and Postman as `%20`. The fixture includes `include` on a body path, which Mesa first refused and now translates.

The same day a second collection exercised the later grammar in Postman CLI, signed out, and in Mesa against one loopback server: `above`, `below`, `at.most`, `lengthOf`, a length comparison, `not` on a value and on the body text, `exist`, `test.skip`, a `$guid` made in a pre-request script and a literal. Both sent the same request and failed the same one of its checks. On 2026-12-31 a third collection of eight requests, with both kinds of rule, sent the same five calls in the same order from both.

They differ after a failed check: Postman still stores a variable the script sets, and Mesa withholds the capture, so the next step that reads it fails without being sent.
