# API Studio local automation

`mesa api automation --json` reads one action on stdin. For example, `{"action":"configure","route":"/health","seconds":60,"retries":1,"example":{"ok":true,"failFirst":1}}` makes the first attempt return 503 and its retry return 200. Only `ok` and `failFirst` survive from the example. Use `/missing` for an unmatched request. `resume` starts with a check, `tick` runs when due, `run` checks now, `pause` stops further checks, `forget` clears the history and `inspect` only reads. Each takes the form `{"action":"inspect"}`. `keepRuns` in configure keeps from 1 to 50 runs, 50 by default. `forget` leaves the counters and the last known health, so it never repeats a notice. The monitor keeps the time of the last failure or recovery transition in `transitionAt` (ms) even when the run leaves history. Configure replaces every setting, so send the examples and calls again with it.

A **local flow** is the monitor's saved check, boolean mapping and two branches. For example, add `"flow":{"endpoint":"/ready","map":"retried","onTrue":"verify","onFalse":"pass"}` to configure and set `route` to `/ready`. The mock serves GET on `/health` or `/ready`. Only an exact match returns the example. Missing responses and unmatched requests fail before branching. The default flow serves `/health`, maps the last response's `ok` and passes on true. The alternative `retried` maps whether the check took more than one attempt. Each branch can `pass`, `fail` or `verify`. Verify sends the mapped boolean as `ok` once to a new loopback POST `/verify` mock. True returns 200 and false returns 422.

## Calls after the first check

Set a branch to `steps` to go on to further calls, each answered by its own temporary mock from `examples`:

```json
{
  "action": "configure", "route": "/health", "seconds": 60, "retries": 1, "example": {"ok": true},
  "examples": [
    {"method": "POST", "path": "/orders", "status": 201, "body": {"id": 42, "status": "open"}},
    {"method": "GET", "path": "/orders/42", "status": 200, "body": {"status": "paid"}}
  ],
  "flow": {
    "endpoint": "/health", "map": "ok", "onTrue": "steps", "onFalse": "fail",
    "steps": [
      {"method": "POST", "path": "/orders", "map": "/id", "equals": "", "onTrue": "next", "onFalse": "fail"},
      {"method": "GET", "path": "/orders/{value}", "map": "/status", "equals": "paid", "onTrue": "pass", "onFalse": "fail"}
    ]
  }
}
```

- An example answers only its exact method and path, and two examples cannot share both. Anything else gets HTTP 404, counts as unmatched, is listed in the Mock tab and fails the run. Queries, headers and bodies are not matched.
- Saving an example keeps field names that read as identifiers, booleans and whole numbers up to six digits. It keeps one-word text only in `status`, `state`, `type`, `kind`, `result` or `phase`. Fields that name a credential and all other text become `[redacted]`, and other numbers become 0. Paths are saved as typed, so use invented ones.
- `map` is the JSON pointer of one scalar. It goes to the next call as `{value}` in its path, and as `{"value": ...}` in a POST body. The first call gets the check's mapped boolean. A value that is not a plain path segment stops the flow before sending.
- A status under 400 with the mapped value equal to `equals` takes `onTrue`. Empty `equals` accepts any value. Every other answer takes `onFalse`. No response and unmatched calls always fail. Calls run in order, and the last one must not go on to a next.
- A branch of `again` repeats its call with the value it just mapped, for example to read the next page, or with the same one while the answer has none. To wait for a state, leave `{value}` out of the path. `repeat` on the call sets how often, from 1 to 20 (10 when left out). A loop still asking after that fails the run. No loop goes back to an earlier call.

## Runs, agents and webhooks

- Supply a unique `runId` on `resume`, `run` or `tick` to allow cancellation. Pipe `{"runId":"check-1"}` to `mesa api cancel --json` in the same profile to stop that operation. A cancelled check stays in history without changing health or pausing the schedule. Cancellation cannot undo a request already sent.
- After inspecting a failed run, `{"action":"diagnose","id":"<history id>","agent":"codex","approved":true,"runId":"ask-1"}` asks the selected agent which part to check. Choose an installed headless agent (`codex`, `claude` or `antigravity`). Antigravity CLI (`agy`) can search the web. Only statuses, the mapped boolean, branches and which calls were unmatched go with the fixed question. The answer is limited to route, example, mapping or transport. The exact input and the answer stay with the run. The scheduler never asks. Diagnosis also accepts cancellation.
- For test traffic you control, `{"action":"capture","runId":"hook-1"}` waits up to 60 seconds. In another terminal, inspect the same profile for `webhook.url`. POST a JSON object with boolean `ok` to that exact URL using HTTP/1.1 and Content-Length (8 KiB maximum including headers). The disposable receiver closes after one valid event, timeout or cancellation. Only the boolean, event ID and times remain. `keepHours` (1 to 168, default 24) sets when the event expires. The next command or scheduler tick deletes it. Headers, extra fields and the receiver URL are discarded.
- Inspect the event, then use `{"action":"clear","id":"<event id>"}` to delete it or `{"action":"replay","id":"<event id>"}` to consume it before one POST to the temporary verification mock. Replay never retries, even after a transport failure. A new capture requires an empty slot.
- Checks that a sleep, a shutdown or a stopped runner passed over are never repeated. `missed` counts them, also when you pause or change the interval first. When pausing or changing the interval, Mesa counts deadlines strictly before the change. The next run keeps them as `gap`, with how many `runs` and when the first was due (`from`, in ms). Until then `gap` is on the monitor.
- In the app, Pause cancels a check that is running and then pauses. The Mock tab offers a change you can save for each unmatched request, or explains when the resolved path cannot be saved as an example.
- `pause` waits up to 30 seconds for a running check to end. A notice is recorded under the same lock, so none is sent once pause has returned.

## Evidence for #1894

| Check | Kind |
| --- | --- |
| CLI case `api_automation_run`: real loopback sockets and curl, mocks, matching, sanitizing, retries, transitions, mapped calls, capture, replay, expiry, cancellation and pause | Fixture home, scheduler clock, Inbox and agent executables are simulated |
| Desktop cases matching `automation run`: editing, saving, inspecting, cancelling, pausing a running check, missed checks, mending unmatched traffic, diagnosing, forgetting | Bridge and all Mesa answers are simulated |
| Sleep and missed runs | Simulated by moving the fixture clock |

Not exercised: the real macOS scheduler, a real Mac sleep, a signed-in agent, the native app window and a third-party webhook sender. A Mac that is asleep or off runs nothing, so a local monitor is no uptime guarantee.
