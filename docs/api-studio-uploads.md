# API Studio file sends

In Body, choose **binary** for a single file or **form-data** for a mix of text and files. Choose each file for this send. Check the destination, file names and sizes before confirming. Saved names and imported paths never authorize reading a file. A send clears the selections.

## CLI

Pipe JSON to `mesa api send --json`. Keep the regular `request` and `variables`, with `request.body` set to an empty string. Confirm the resolved destination with `connection.origin`. Add `files` beside `request` on stdin only. Each entry contains a basename and the file's padded standard base64. For example, these fields send three bytes as a binary body.

```json
{
  "request": {
    "id": "demo", "name": "Upload", "folder": "", "description": "",
    "method": "POST", "url": "http://127.0.0.1:8080/upload",
    "headers": [], "body": "",
    "bodyDraft": { "mode": "binary", "format": "Text", "file": "sample.bin" },
    "settings": { "timeoutMs": 30000, "maxRedirects": 10, "followRedirects": false, "verifyTls": true, "httpVersion": "Auto" }
  },
  "variables": [],
  "connection": { "origin": "http://127.0.0.1:8080" },
  "files": [{ "name": "sample.bin", "base64": "AP8B" }]
}
```

To send a file with Basic authentication, set `request.auth` to `"basic"` and include `connection.credentials` with `username` and `password` alongside `connection.origin`. Supply credentials on stdin for that send only.

For multipart, replace `request.bodyDraft` with the following draft.

```json
{
  "mode": "form-data", "format": "Text",
  "multipart": [
    { "key": "tag", "value": "blue", "enabled": true, "description": "" },
    { "key": "tag", "value": "sample.bin", "file": true, "enabled": true, "description": "" }
  ]
}
```

Use `"files": [{"index": 1, "key": "tag", "name": "sample.bin", "base64": "AP8B"}]`. Supply one entry per enabled file in row order. The zero-based index counts disabled rows too. The key and name must match the draft. Omit `files` for text-only forms.

Mesa sets the multipart boundary. Binary defaults to `application/octet-stream`. The 1 MiB request limit includes all multipart framing and expanded text fields.
