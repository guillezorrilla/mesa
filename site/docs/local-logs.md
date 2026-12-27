# Local logs and checks

Use the Logs pane for output from your project. Use [Cloud logs](/docs/logs) for Google Cloud errors, deploys and production requests.

## Find the right process

Open the session and press Cmd+Shift+L. Check the checkout first. Run `mesa logs sources tide-api` to list containers, sessions with output logs and log files for that project. Use [log files](/docs/cli#mesa-logs-files) to inspect available files.

## Reproduce a failure

Repeat the failing action once. Note the time, service and request ID. Follow the same request across sources. Remove tokens, payloads and personal information before sharing a log excerpt.

## Run project checks

Inspect the project's configured check before approving it. Open **Checks** with Cmd+Shift+H or run `mesa check tide-api`. On failure, inspect the errors and full log, then rerun after the fix. Compare [the diff](/docs/reviews) before posting a review.
