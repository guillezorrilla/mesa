# API Studio contracts and workspace handoffs

## Review a local contract

Choose API specs on this Mac. Import a specification adds its requests without a comparison. Enter the absolute Git checkout root, a relative OpenAPI 3 file and the starting branch, tag or commit. Leave the target empty to check uncommitted changes or enter another revision. Mesa reads local JSON and YAML references without fetching or changing the sources. Resolve working tree conflicts first.

Changes lists removed operations, removed response codes, changed JSON response types, new required parameters, request bodies and top-level JSON fields. A response type counts when a field, list item or map value documented before can now hold another type, null included. `oneOf` and `anyOf` choices, types missing on either side and removed response fields are not reported. Media types ignore case and parameters. A lint finding flags a partial comparison if either revision exceeds 1000 response schema parts per operation, uses oversized field paths or holds a reference with fields beside it. The route comparison uses methods and paths, and reads `:shipId` and `{{shipId}}` as the OpenAPI parameter `{shipId}` when the names match. Choose missing requests to append to the selected collection, or use Requests to create an independent draft. Existing requests and their local settings stay intact. Set the base URL and variables before sending.

To compare a Native Git v3 collection instead, enter its existing relative folder, for example `postman/collections/Fleet`. Mesa reads nested HTTP `*.request.yaml` files and fingerprints `.resources/definition.yaml` files at the selected revision. Unstaged deletions appear as missing requests. The 128-file and 8 MiB limits include any request you create. It never runs scripts or resolves environment values. For a local fork, open its checkout or choose a locally available branch as the target.

With the target blank, choose an operation under Edit the working tree. Create v3 request adds one missing request with a placeholder host in the chosen folder. Existing files, including extensions and inherited settings, stay untouched. Save method changes just the method key in the displayed JSON or YAML file, following local path references. Cancel edit discards the selection. Shared path items, collisions, edits that break local `$ref` or `operationRef` links and files over 2 MiB require editing outside this dialog. Mesa stages nothing. Review again after each write, branch switch or external change. Resolve unmerged files in Git before retrying.

Inspect the JavaScript client and the command line before exporting either file to the local profile. Both are one file without packages, for Node 18 or newer, and the client also runs in a browser.

```js
import { createClient } from './client.mjs';
const api = createClient({ baseUrl: 'https://api.example', headers: { authorization: `Bearer ${token}` } });
const { data } = await api.getShip({ path: { shipId: 7 }, query: { tide: 'high' } });
```

```sh
API_BASE_URL=https://api.example node api.mjs getShip --path.shipId 7 --query.tide high
```

Methods take the contract's operation IDs, or the method and path when it has none. Missing required values are refused before sending, a redirect is not followed, and an answer outside 200 to 299 throws `ApiError` or exits 1. The command reads a sign-in from `API_AUTHORIZATION`. An object body is written as JSON or as a form, as the contract says. Give any other type as text, a Blob or FormData. Neither knows response types or cookies. Parameter names come from the contract, values never do.

Choose an operation under Requests to open its documentation, or search Documentation for methods, routes or response codes. Export HTML writes a standalone reference you can open offline. HTML and Markdown include all operations even when the preview is filtered. Set `info.x-mesa-brand` in the selected specification to a public label of up to 48 ASCII letters, digits, spaces or hyphens. Mesa omits the ordinary OpenAPI title.

For JSON object bodies, the examples use synthetic values for simple top-level required fields. Nested objects and arrays start empty. Check the brand, field names and routes before sharing. Source descriptions, examples, server hosts, local settings and variable values are excluded. A changed export is never overwritten. Move it aside to regenerate.

For the CLI, start with a read-only review.

```sh
printf '%s\n' '{"repository":"/work/fleet","spec":"openapi.yaml","base":"main","target":"next","collection":[{"method":"GET","url":"{{baseUrl}}/ships"}]}' | mesa api contract --json
```

Repeat with the returned `data.snapshot` as `snapshot` and an `action` of `draft`, `append` or `export`. For `append`, an optional `selected` array names missing operations such as `POST /ships`. Use `exportHtml` for offline HTML, `exportSdk` for the client and `exportCli` for the command line. A changed input requires another review.

`contract/client.test.ts` runs the client and the command line in Node against a loopback server.

For working tree edits omit `target`. Supply `native` instead of `collection` to select a v3 folder. Repeat the same input with the snapshot and the fields below. A successful write returns `data.written`, the relative file to inspect with Git.

| Action | Additional fields | Result |
| --- | --- | --- |
| `createRequest` | `"operation":"POST /ships"` | Add the missing request to the v3 folder |
| `changeMethod` | `"operation":"POST /ships","method":"PATCH"` | Replace the reviewed operation's method in its source file |

## Share saved definitions

Choose Handoff, enter a public author label and select the collections. Optionally choose a Git checkout and a new relative path ending in `.mesa-api.json`. Review the JSON before copying it or creating the file. Mesa checks the saved revision again and never stages, commits or pushes the file.

A handoff is an unsigned snapshot. Check the author in Git. Revision numbers belong to the source profile and cannot be compared across profiles. The file carries workspace, collection, request, variable and header names, methods and simple template references. Check the names yourself. Literal paths are masked by default. Only opt in after checking paths for IDs or credentials. Hosts, query names and values, fragments, literal header and body values, environments, descriptions, source links, presets, folder structure, checks, transport settings and history stay out.

## Restore an earlier version

Choose Import and open a file, paste JSON or select From Git revision. For Git, supply a checkout root, relative handoff path and branch, tag or commit. Leave the revision empty for the working tree. A changed handoff can also open from the session Git panel.

Compare requests by name. Copy adds a separate draft with fresh IDs, disabled headers and empty variables. Merge takes single changes into the matching local collection, as described below. Skip leaves a collection out. Each query filter becomes a pair such as `{{queryName1}}={{queryValue1}}`. Fill in the name and value separately, or edit the rows in Params before sending. Older handoffs with `{{query}}` restore one blank pair. Add any other filters in Params. Requests marked as needing authorization stay blocked until you choose how to authenticate. Local-only requests remain in place. Cancel leaves all drafts untouched. The Git source and destination library are checked again before adding the drafts. Save all checks the library revision under lock. A stale save leaves edits open. Preserve edits before reloading. Only exported definitions can be recovered from the handoff.

```sh
printf '%s\n' '{"workspace":"west","revision":1,"author":"Bea","collections":["fleet"]}' | mesa api share --json
printf '%s\n' '{"repository":"/work/east","file":"fleet.mesa-api.json","target":"main"}' | mesa api handoff --json
mesa api import --json < fleet.mesa-api.json
```

To create a file, repeat the share request with the preview's `data` object as `reviewed` and a `destination` object containing `repository` and `file`. To recheck a Git handoff, repeat the handoff request with the returned `data.snapshot` as `snapshot`. Save accepted drafts with the existing revision-checked `mesa api save` flow.

## Merge changes from another checkout

Choose Merge on a collection that matches one local collection by name. Mesa lists requests and variable names that were added, edited or removed, with both routes. An edit also shows the headers, body template and capture each side holds where they differ. A literal value is named, never shown. Nothing is selected at first, and Apply stays off until you accept a change. Applying changes the open draft only. Undo import restores the collection as it was, and Save all writes it.

An accepted edit replaces only the listed parts. The local host, credentials and any path segment the handoff masks stay as they are. A query containing credentials stays local because the masked filters cannot identify the credential. A replaced query or body arrives as a template to fill in, and new headers arrive disabled. Descriptions, folders, checks and settings are never touched. Requests that use a protocol client, a script or other runner hooks are kept.

For From Git revision, enter the commit both copies started from as the Starting revision. Mesa then marks where each change was made. If the starting revision has no unique collection with that name, choose another revision or explicitly clear it to compare without a base. Work done only here cannot be removed or overwritten, and a field changed on both sides is marked Conflict. A path is also marked when the starting revision masks a segment that now differs, as an edit made here would be hidden. The bulk action leaves out conflicts, repeated names, missing headers and removals without a starting revision, so check those one at a time. Without a starting revision every difference is offered, including removal of requests that exist only here, so read each one. A change to a masked path segment or to a literal body or header value cannot be detected.

Restored headers are disabled, and a disabled header is not exported. Turn them on before sharing a copy back. Otherwise the other side sees them as missing. Merge lists missing headers as a separate change with their names, keeps them when you accept the request's other edits, and never takes the removal in bulk. Repeated names are matched row by row, and a header changed on one side and removed on the other is marked Conflict.

For the CLI, add `"base":"<revision>"` to the `mesa api handoff` request. Pass one collection from its `data.draft.collections` as `incoming`, `data.base.collections` as `base` and the saved collection as `local`. The answer holds `changes` and the resulting `collection`. Repeat with the IDs to take in `accept`, then save through `mesa api save`.

```sh
jq -n --slurpfile local fleet.json --slurpfile review review.json '{reconcile:{local:$local[0],incoming:$review[0].data.draft.collections[0],base:$review[0].data.base.collections,accept:[]}}' | mesa api handoff --json
```

## Review changes and package references

A handoff can contain a subset of a workspace. An absent collection or request might have been removed upstream or left out deliberately. Review the local-only names before choosing Copy, Merge or Skip per collection. Mesa compares names, methods, URLs, response captures, bodies and headers. The comparison marks disabled headers, even when their names and references match. Masking can explain a difference. A matching name alone does not establish common ancestry. Keep both drafts when the same request changed on each side.

Collections with a built-in `lodash.get` response capture start unchecked. Select one explicitly in Handoff or list its ID in `collections` on `mesa api share`. Check the response path and variable name in the preview, for example `"lodashGet":{"source":"data.id","name":"shipId"}`. The recipient sees the mapping before copying. Only Run collection applies it. No response value, package code or package installation travels with the file. Mesa refuses captures on requests with response checks because the handoff omits the checks that decide whether to capture a value. Other runner hooks, scripts and protocol clients prevent sharing the selected collection. See [ADR-0064](adr/0064-api-collection-runs.md).

## Verification for #1895

The focused desktop case `workspace sharing` passed locally with the shared fake bridge. It exercised a stale export, selection defaults, a changed Git snapshot, cancellation, reopening, same-name edits, a capture preview, local-only items, Skip and Copy. It checked that the private fixture value stayed out of the comparison and that no save or send occurred.

A second desktop case accepts one of two edits, checks that Apply stays off with none accepted, saves the merge and restores the saved collection with Undo import. It uses the fake bridge, so it does not exercise the Rust comparison.

A third desktop case checks that the bulk action leaves out conflicts, repeated names, missing headers and removals of unknown origin.

The CLI fixture `api_workspace_sharing_missing_headers_need_their_own_acceptance` awaits CI. It checks that accepting an edit keeps headers the handoff lacks, and that removing them takes its own acceptance. `api_workspace_sharing_headers_keep_conflicts_and_repeats`, also awaiting CI, checks headers added, edited or removed on both sides and repeated names.

The CLI fixture `api_workspace_sharing_reconciles_two_checkouts` passed on CI with #1930. Two disposable profiles edit one handoff. It checks each side of the comparison, refusal of a local-only removal, retained private values, a stale save, a changed source and a return to the previous revision.

The CLI fixture `api_workspace_sharing_shows_both_sides_of_a_masked_conflict` awaits CI. It checks the text of both sides, a masked starting path and that a private host and header value stay out.

The CLI fixture `api_workspace_sharing` passed on CI with #1930. It uses disposable Git repositories and invented values to check file creation, canary exclusion, stale inputs, restoration from a pinned revision, preservation of environment values and rejection of unsafe package fields. Require a nonzero count for each command.

```sh
(cd rust && cargo test -p mesa-cli --test app api_workspace_sharing)
pnpm exec vitest run apps/desktop/src/features/api -t "workspace sharing"
```

On 2026-12-30 two disposable profiles and one local checkout ran the export, file creation, canary, overwrite refusal, changed source, earlier commit, stale save and recovery steps with a debug build of 4999bb460, and again with network access denied on a later debug build of unrecorded commit. Both builds predate Merge.

Live verification of Merge in the app remains open. With two isolated profiles and checkouts offline, export a saved collection, inspect the file for canaries, commit it locally and edit the same request on both sides. Cancel and reopen, change the source after preview and check that Add refuses it. Repeat with a changed destination. Copy only the accepted collection, then recover a removed collection from the earlier commit and verify that unrelated drafts survive.
