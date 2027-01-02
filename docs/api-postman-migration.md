# Moving local Postman exports into API Studio

Open Import, then Migrate from Postman. Include one folder per source workspace under a common root, or select individual files. Mesa uses the first differing folder for bulk routing. The destination selector on each file overrides the folder. Folder names never grant access or identify a collection.

Choose a ZIP or up to 200 files, 8 MiB each and 32 MiB total. A ZIP is limited to 8 MiB compressed, 200 entries and 10,000 requests. Mesa reads it in memory and rejects unsafe paths and nested archives. For one definition, Files and Paste text also accept Postman v2.x, OpenAPI 2.0 and 3, [RAML, Smithy and AsyncAPI](#raml-smithy-and-asyncapi), cURL and the exports of [other API tools](#other-api-tools). Globals become an environment.

## Inventory

A bulk export can be incomplete. Include locally saved authorized responses under `collection` or `environment`, plus a workspace listing if available. The listing can be under `workspace` or at the root. Recognized lists are `collections`, `environments`, `globals`, `workspaces`, `monitors`, `mocks` and `apis`. Use arrays of IDs or records with `id` or `uid`, or maps keyed by ID. For example, this invented listing refers to two collections and a hosted monitor.

```json
{"workspace":{"collections":[{"id":"harbor"},{"id":"boats","access":false}],"monitors":[{"id":"tides"}]}}
```

Mesa matches an exact source ID within the same kind. Globals and ordinary environments remain distinct during matching. An empty listing produces a warning and needs no skip confirmation. File numbers point into the selected batch. Duplicate IDs remain ambiguous. An absent definition is missing, explicit `access: false` or numeric `status: 403` requires access, and hosted resources are unsupported. Without a listing Mesa can account only for the supplied files. No account discovery, reference downloads or script execution occurs.

For loose files, `mesa api plan --json` accepts a `sources` array in file order. Use the preview's `sourceKind`, the corresponding hashed `postmanId` (or `workspaceId` as `postmanId`), and any `references`. Keep an empty object for each failed file. The result contains a reference list per file, using the same resolver as `mesa api archive --json`.

Copy preview report includes planned outcomes even when no drafts can be added. Each entry identifies the original file and destination by number. Request positions follow the parsed request list. Resource positions follow source traversal. Unsupported includes omitted settings, examples Mesa could not keep and unsupported hosted resources. Disabled script markers count as preserved inertly on copy or replace, and skipped otherwise. Authorization settings count once per source, even when multiple requests inherit them. Each disabled event gets its own marker in the collection description, even when warnings repeat. No script text is stored. [Event translation](adr/0064-api-collection-runs.md) explains which checks convert and which requests remain blocked.

## What a request keeps

- Raw, form, multipart, file and GraphQL bodies become drafts of the same kind. A file keeps only its name: choose it again when sending. Values that look like credentials are cleared.
- Path variables are written into the URL. Disabled and described query rows stay in Params.
- Bearer, API key and OAuth 2 auth whose value is one variable become a header, ready once the variable has a value. Basic, Digest, NTLM, AWS, Hawk, EdgeGrid and OAuth 1 keep their method and ask when sending. Any other method blocks the send until you choose one.
- Saved examples come with their status, headers and text body, up to 20 a request and 1 MiB each. Credentials are masked. Binary bodies and cookies are left out.
- Redirect, protocol and timeout settings carry over. Turning TLS verification off does not, and is counted as unsupported.
- An OpenAPI file gives required query and header inputs, a JSON body from its example or schema, sign-in and a status test. References inside the file are followed. References to other files or hosts are skipped with a warning.

## Other API tools

Files, Paste text and `mesa api import` also read these exports. Each becomes a collection by the rules above: credentials are cleared, file paths are dropped and nothing runs.

| Tool | File | What comes over | What is only counted |
| --- | --- | --- | --- |
| Insomnia | Version 4 in JSON or YAML, version 5 in YAML | Folders, requests, path parameters, sign-in kinds. The base environment becomes the collection's variables, and each sub environment an environment | Cookies, folder variables, unit tests, API specifications, gRPC and WebSocket requests |
| Hoppscotch | Collection or environment JSON, one or a list | Folders, requests, GraphQL, inherited headers. A request's own variables are written where it uses them | Folder variables, saved responses |
| Thunder Client | Collection or environment JSON | Folders, base URL, path parameters, tests for one status code | Other tests hold the request for review |
| SoapUI, ReadyAPI | Project XML in one file | SOAP envelopes with their action, REST resources with their parameters, project properties | Test case steps, assertions, mock services |
| JMeter | Test plan `.jmx` | HTTP samplers with the defaults, headers and variables around them, status code assertions | Threads, loops, timers, listeners, disabled elements, requests under a condition |

A request that needs the other tool to work, through a script, a template tag, a function or a value from another step, stays blocked until a person reviews it, as a Postman script does. XML with a DTD is refused.

On 2026-12-30 exports from the public repositories of Insomnia, Hoppscotch, SoapUI and JMeter, and three public Thunder Client collections, were read with the built CLI. Every request in them was found, except one JMeter sampler whose method is a JMeter function, which the report counts. They were not sent. `api_tools_exports_import_and_run` imports and sends invented ones. No ReadyAPI file was available: its support rests on the shared project format. The name field of a Thunder Client environment was not checked against a real file.

## RAML, Smithy and AsyncAPI

Choose a definition together with the files it names, loose, as a folder or in a ZIP. OpenAPI and AsyncAPI follow each `$ref` into them, RAML its `!include` and libraries, and Smithy files that share a namespace or use one another become one model. A file that another took in is listed as a part of it. Paths count from the file that names them. Mesa reads nothing outside the files you chose, on disk or online, and the report says what was missing. From a shell, pipe `{"files":[{"file":"api.raml","text":"..."}]}` to `mesa api archive --json`.

A greedy Smithy label such as `{key+}` keeps its plus sign, also in the variable `{{key+}}`. Its value may hold several path segments, which are encoded one by one.

| Format | What comes over | What does not |
| --- | --- | --- |
| RAML 0.8 and 1.0 (`.raml`) | Nested resources, required parameters, bodies from types, JSON schemas or examples, traits and resource types with their parameters, sign-in kinds | Overlays, a second media type |
| Smithy 1 and 2, as `.smithy` or the JSON model | Operations with an `http` binding: labels, query, headers, payload, mixins, bearer, basic and API key sign-in | Operations of protocols without that binding, such as `rpcv2Json`, which are counted and get no made-up route, and AWS signing, which asks before sending |
| AsyncAPI 2 and 3 | One request per operation for a WebSocket, MQTT, Kafka or HTTP server, with an example message. Mesa takes the other side: it sends what the application receives | Other protocols, which are counted, message headers, replies and a second server |

On 2026-12-31 the built CLI read 38 models from Smithy's own OpenAPI converter tests. The methods and paths equal that converter's output in all 37 that have an HTTP binding, greedy labels included. The last has only `rpcv2Json` operations, and Mesa names its protocol and reports that there is nothing to import. It also read the public RAML and AsyncAPI example files: those with operations of a supported kind became requests, and none was sent. Read as whole folders, the public RAML examples gave more: the banking API 21 requests in place of 9, the shopping API 20 in place of 13. Three of the folders still report a skipped part.

## Apply and undo

Open Details to compare with the local draft and see changed field names, local-only items and changes to the order of matched requests. Replace adopts the incoming default run order. Copy creates a separate definition. Merge adds unique requests and variables. Replace overwrites local edits. Details also applies a choice to similar matches of the same kind in one destination. With several items, skip all and select individual rows. Acknowledge unreadable members before proceeding. Cancel leaves the library alone.

Add to workspace stages drafts. Save all submits one revision-checked library. Retry a failed plan with Try again. If a save conflicts, reconcile the newer library before saving. Undo import restores all destinations together and refuses to discard subsequent edits. Save all keeps the latest batch available after reopening. Save all again to persist an undo. Copy the detailed report before leaving. Only totals and the affected definitions and navigation are kept for recovery.

The desktop passes an optional `importUndo` checkpoint with the same revision to `mesa api save --json`. Mesa validates both snapshots against their full destination workspaces, encrypts the checkpoint with a profile key in [Mesa's secret store](adr/0049-mesa-on-linux-secrets-services-and-updates.md), and commits it with the new revision in one write. Treat `api list --json` and save replies as private. They include the unlocked previous drafts. Saving without a checkpoint clears recovery. If the checkpoint fails validation, Save all without import undo discards the latest batch's undo only after the current library passes validation and saves. If the key is unavailable, reload after restoring access before saving again.

Copy report omits paths, labels, bodies, variable values and source IDs. Copy Postman v2.1 template exports an HTTP skeleton. Status and time checks go with it as tests. The description of each request counts the checks, captures and run rules that were left out. A request that needs one of those stops before it is sent, in Postman and after an import here, until you restore it. Restore the base URL, routes, query values and bodies locally, review disabled headers and choose authorization before sending. Saved drafts are plain text. Inspect custom data before saving. Keep the original files for scripts and for anything the report lists as unsupported.

## Verification for #1887

- The two `migration roundtrip` cases in `import/migration.test.tsx` passed locally with Happy DOM and the shared fake bridge. They exercised cancellation over unsaved edits, ID and name matches, reordered requests, an empty listing, copy, merge, skip, replacement, interrupted planning and retry, folder routing, one save and undo across two destinations, and report redaction. These tests used simulated CLI replies and in-memory saves.
- Rust verification remains with CI. Run `cargo test -p mesa-cli --test app api_migration_roundtrip` from `rust/` for real parsing in the isolated fixture, loose and ZIP matches for same-ID globals and environments, duplicate disabled events, unsafe members, credential canaries, export and reimport, stale revisions and restoration.
- Live verification remains open. Use an isolated profile with invented West and East folders, same-name collections, a renamed ID, disabled event, corrupt member and secret canary. Verify keyboard navigation and wrapping at narrow width, compare counts before saving, cancel, retry, export and reimport, undo and compare both original drafts and source files. Check both clipboard outputs for the canary.
