# ADR-0064: API Studio runs declarative checks and refuses scripts

Status: accepted
Date: 2026-12-29

## Context

Issue #1891 needs the same ordered HTTP exchanges and assertions on the desktop and in user-run CI. A collection may come from someone else. The desktop can call Mesa commands and the CLI can reach the profile. Neither is an isolation boundary for imported code. Silently dropping a setup or test hook can change a request or turn a failure into a pass.

## Decision

Rust preflights the selected requests before starting curl. Postman imports propagate a `requiresScript` marker from the collection, folder, item or request and discard code. A marked request blocks the entire selection, including earlier steps. The CLI identifies the item by JSON pointer into the submitted collection. The desktop can name it locally. A single send also refuses the marker. Old imports that already discarded events have no evidence to recover. Reimport those collections before relying on this check.

| Capability | Desktop and local or user-run CI |
| --- | --- |
| Status, elapsed time and JSON pointer presence | Shared API Studio checks in saved order |
| Data-driven HTTP application tests | CSV or JSON rows, one-step JSON capture, bail, cancellation, time limit |
| Inherited pre-request and post-response code | Blocked before execution |
| Package loading, async callbacks, hook deadlines | No runtime. Unavailable packages and slow hooks are refused without evaluation |
| Visualizers and browser application tests | No markup execution, browser automation or application scripting |

Any future script runtime needs a separate decision covering process isolation, explicit capabilities, package provenance, CPU and memory limits, async completion, cancellation and safe rendering. This checkpoint launches no interpreter.

## Run contract

Pipe JSON to `mesa api run --json`. Supply a Mesa `collection` object from `api list` or an import preview. All other fields are optional. This example assembles a plan from an invented local collection file using jq.

```sh
jq '{collection: ., folder: "Fleet", runId: "fixture-1", bail: true,
     dataset: {format: "csv", text: "ship\none\ntwo\n"}}' collection.json |
  mesa api run --json
```

- A folder includes descendants. Default order is the collection array. An explicit `order` lists every selected request ID once. Each row runs in that order. Without data there is one iteration.
- Enabled `variables` pairs override collection variables. Dataset columns override both. JSON dataset text is an array of objects with scalar string, boolean or number values. Use trusted data because variables can set destinations.
- `captures` maps request IDs to JSON pointers. A successful step can provide a scalar of up to 64 KiB as `{{previous}}` to the next step in that row. The capture cannot change its origin. It is cleared on failure and at row boundaries.
- Requests with inherited or unresolved authorization, credential headers or per-send connection material require an individual send. File and multipart drafts are export-only. Redacted response values cannot be chained.
- The runner accepts up to 8 MiB of input, 128 columns, 1,000 steps total and `timeoutMs` up to 300000 (default). Per-request timeouts and transport size limits still apply. A failure stops the run when `bail` is true. HTTP status is an assertion only when configured.
- Supply a unique `runId` of 1 to 64 letters, digits or hyphens for cancellation. From the same profile, pipe `{"runId":"fixture-1"}` to `mesa api cancel --json`. Cancellation stops the active curl and later requests. It cannot undo an exchange already sent.
- A valid run returns a report in `data`, including failures. Exit codes are 0 for passing, 1 for failed or bailed, 2 for invalid or unsupported input, 9 for the run timeout and 130 for cancellation. Rows start at 1. Each `requestIndex` starts at 0 in the original collection. Reports omit names, IDs, URLs, payloads, headers, variables, pointer text, raw transport errors and script source.

## Evidence

The CLI case `api_collection_run` uses a fixture home and a fake curl. The desktop case `collection run` uses the shared test bridge. Both check the second row's HTTP 422 against an expected 200. These are isolated fixtures. Live execution, CI infrastructure and a script runtime are outside this evidence.
