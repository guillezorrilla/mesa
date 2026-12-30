# API Studio workspace handoff

In API Studio, save the workspace, choose Handoff, and enter a public author label. Preview and check every name before copying the JSON. A changed file named `*.mesa-api.json` can open in API Studio from the session Git panel. Keep a previous copy or Git revision for recovery.

A handoff is a local, unsigned snapshot. The author label is supplied by the writer. The revision belongs to the source profile's library and has no ordering across profiles. Anyone with a copy can read and change it. Mesa creates no account, grants no access and cannot recall a copy. Use Git history to check who changed a file.

## What travels

The file carries workspace, collection, request, variable and header names, methods and simple template references. Literal path segments are masked by default. Only opt in after checking paths for IDs and credentials. Hosts, query strings, fragments, literal header and body values, environments, descriptions, source links and personal history stay out. Folder structure, checks and transport settings are omitted. Review labels and names yourself since they can contain arbitrary information.

## Recovery

Use Import or Handoff > Restore from file. Compare the incoming definitions with same-named local collections. Copy adds an independent draft and Skip leaves the collection out. Headers and variables start disabled. Check the target, credentials and body before sending. Save all checks the local revision. A stale save leaves the draft open. Preserve any edits before reloading. Restoring a file recovers only its exported definitions.

## CLI

Use the saved workspace ID and library revision. With invented data, an export and a read-only preview look like this.

```sh
printf '%s\n' '{"workspace":"west","revision":1,"author":"Bea"}' | mesa api share --json > review.mesa-api.json
mesa api import --json < review.mesa-api.json
```

Choose a fresh filename. The import accepts either the CLI envelope or its data object. Save only after review, through API Studio or the existing revision-checked `mesa api save` flow.
