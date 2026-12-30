# ADR-0064: API Studio translates a bounded subset of Postman events

Status: accepted
Date: 2026-12-29

## Context

Issue #1891 needs the same ordered HTTP exchanges and assertions on the desktop and in user-run CI. A collection may come from someone else. The desktop can call Mesa commands and the CLI can reach the profile. Neither is an isolation boundary for imported code. Silently dropping a setup or test hook can change a request or turn a failure into a pass.

## Decision

Imports translate a closed set of Postman 2.1 events to typed Rust operations. Mesa never evaluates JavaScript. It never retains source, test titles, package arguments or markup. A request inherits events from the collection, nested folders, item and request, in that order. The importer must recognize each complete enabled event. If any part is unsupported, it discards all partial conversions for that request and records a reason.

Rust checks every selected request before starting curl. A blocked request stops the entire selection, including earlier steps. The CLI identifies the item by JSON pointer into the submitted collection. Desktop shows the local folder and request name. A single send refuses runner-only operations. Status and response-time assertions become ordinary editable checks. Reimport earlier collections to pick up events discarded by older versions.

| Capability | Desktop and local or user-run CI |
| --- | --- |
| Status, headers, elapsed time, JSON presence, type and equality | Shared API Studio checks in saved order |
| HTTP application tests | CSV or JSON rows, one-step scalar capture, bail, cancellation, time limit |
| Pre-request hooks | One dataset column mapped to a variable for this request |
| Post-response hooks | Up to 32 status or response-time assertions, one named scalar capture, one status view and bounded completion waits |
| Packages | A built-in translation for the lodash.get dotted path pattern. No package installation or package code |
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

### Isolation and limits

Only the configured HTTP request can reach the network. Hooks have no process, file, environment, clock, profile, UI or transport interface. The run reads mapped inputs only from the current data row. Mapped values cannot choose a different origin. Output comes from the redacted JSON response after checks pass. All captures last only until the next selected request in the same row. Nothing writes back to the collection or environment. Select trusted destinations and datasets, since a request can transmit a mapped value to its configured server.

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
- Enabled `variables` pairs override collection variables. Dataset columns override both. JSON dataset text is an array of objects with scalar string, boolean or number values. Use trusted data because variables can set destinations.
- `captures` maps request IDs to JSON pointers. A successful step can provide a scalar of up to 64 KiB as `{{previous}}` to the next step in that row. The capture cannot change its origin. It is cleared on failure and at row boundaries.
- Requests with inherited or unresolved authorization, credential headers or per-send connection material require an individual send. File and multipart drafts require an individual send so the user can confirm the files. Redacted response values cannot be chained.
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

The report contains no browser interactions, user-interface assertions, multi-user load statistics or hosted job history. A private runner must supply its own job scheduling, network access and artifact retention. HTTP timing depends on the host and network.

## Evidence

The CLI cases `api_collection_run` and `api_collection_run_hooks` use a fixture home and a fake curl. The hooks case checks inherited mappings, grouped timing limits, unavailable packages, unsupported templates, completion deadlines, interrupted reports and cancellation. The desktop case `collection run` uses the shared test bridge. The CLI and desktop tests share `selectedRun.json` for two rows in index order 2, 1 with a skipped script and an HTTP 422 on row two against an expected 200. The CLI comparison allows only elapsed time to vary. The desktop bridge simulates the compact response and checks the download payload. The hook timeout cases share `hookTimeout.json`. These are isolated fixtures. Live execution, CI infrastructure and a script runtime are outside this evidence.
