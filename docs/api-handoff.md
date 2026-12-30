# API Studio contracts and workspace handoffs

## Review a local contract

Choose Contract on this Mac. Enter the absolute Git checkout root, a relative OpenAPI 3 file and the starting branch, tag or commit. Leave the target empty to check uncommitted changes or enter another revision. Mesa reads local JSON and YAML references without fetching or changing the sources. Resolve working tree conflicts first.

Changes lists removed operations, removed response codes, new required parameters, request bodies and top-level JSON fields. The route comparison uses methods and paths. Choose missing requests to append to the selected collection, or use Requests to create an independent draft. Existing requests and their local settings stay intact. Set the base URL and variables before sending.

To compare a Native Git v3 collection instead, enter its existing relative folder, for example `postman/collections/Fleet`. Mesa reads nested HTTP `*.request.yaml` files and fingerprints `.resources/definition.yaml` files at the selected revision. Unstaged deletions appear as missing requests. The 128-file and 8 MiB limits include any request you create. It never runs scripts or resolves environment values. For a local fork, open its checkout or choose a locally available branch as the target.

With the target blank, choose an operation under Edit the working tree. Create v3 request adds one missing request with a placeholder host in the chosen folder. Existing files, including extensions and inherited settings, stay untouched. Save method changes just the method key in the displayed JSON or YAML file, following local path references. Cancel edit discards the selection. Shared path items, collisions, edits that break local `$ref` or `operationRef` links and files over 2 MiB require editing outside this dialog. Mesa stages nothing. Review again after each write, branch switch or external change. Resolve unmerged files in Git before retrying.

Inspect the JavaScript templates and curl examples before exporting either file to the local profile. Search Documentation for methods, routes or response codes. Export Markdown writes the full Mesa API Studio reference with curl examples even when the preview is filtered. Check route names before sharing. Source descriptions, examples, server hosts, local settings and variable values are excluded. A changed export is never overwritten. Move it aside to regenerate.

For the CLI, start with a read-only review.

```sh
printf '%s\n' '{"repository":"/work/fleet","spec":"openapi.yaml","base":"main","target":"next","collection":[{"method":"GET","url":"{{baseUrl}}/ships"}]}' | mesa api contract --json
```

Repeat with the returned `data.snapshot` as `snapshot` and an `action` of `draft`, `append` or `export`. For `append`, an optional `selected` array names missing operations such as `POST /ships`. Use `exportSdk` for JavaScript and `exportCli` for curl. A changed input requires another review.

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

Compare requests by name. Copy adds a separate draft with fresh IDs, disabled headers and empty variables. Skip leaves a collection out. Each query filter becomes a pair such as `{{queryName1}}={{queryValue1}}`. Fill in the name and value separately, or edit the rows in Params before sending. Older handoffs with `{{query}}` restore one blank pair. Add any other filters in Params. Requests marked as needing authorization stay blocked until you choose how to authenticate. Local-only requests remain in place. Cancel leaves all drafts untouched. The Git source and destination library are checked again before adding the drafts. Save all checks the library revision under lock. A stale save leaves edits open. Preserve edits before reloading. Only exported definitions can be recovered from the handoff.

```sh
printf '%s\n' '{"workspace":"west","revision":1,"author":"Bea","collections":["fleet"]}' | mesa api share --json
printf '%s\n' '{"repository":"/work/east","file":"fleet.mesa-api.json","target":"main"}' | mesa api handoff --json
mesa api import --json < fleet.mesa-api.json
```

To create a file, repeat the share request with the preview's `data` object as `reviewed` and a `destination` object containing `repository` and `file`. To recheck a Git handoff, repeat the handoff request with the returned `data.snapshot` as `snapshot`. Save accepted drafts with the existing revision-checked `mesa api save` flow.
