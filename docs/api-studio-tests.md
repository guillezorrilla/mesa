# API Studio tests and coverage

A request's tests run when it is sent. `mesa api check --json` and **Run on response** run them again on a captured response, without sending anything. Each one shows what it expects and what the response gave. The pencil opens its fields in the row.

A test looks at the status (one, or a list such as `200, 2xx`), a header, the response time, text in the body or a JSON path. At a path it can check that it exists, its type, its value, what it contains, or compare a number or the length of a list or text. **Does not pass** turns a check around. It still fails when there is nothing to look at, such as a missing path or a body that is not JSON.

## Suggestions

`mesa api check` also suggests tests, as **Generate tests** does in the app. Each has a `from`:

- `response`: what the captured response already passes.
- `contract`: what the OpenAPI file promises for that status, also when the response breaks it. Only the status, required fields and their types count. A nullable field is checked for presence. Optional fields and `oneOf` or `anyOf` choices are left out.

To read a contract, name its project and add the operation on stdin:

```sh
echo '{"checks":[],"response":{...},"contract":{"file":"openapi.json","method":"POST","url":"{{baseUrl}}/v1/orders"}}' \
  | mesa api check --project lantern-cove --checkout /work/review --json
```

`note` says why a contract proposes nothing, for example an undocumented status. A field that is masked in the capture is not proposed from the contract, as its type is unknown. In the app, the contract is the file the collection was drafted from. If it cannot be read, the response's own suggestions remain and the reason is shown.

A suggestion can be edited before it is added. One that repeats a test of the request is not offered or added again. Tests that failed stay as they are.

## Coverage

**Repository > Find repository tests** (`mesa api investigate` with `"kind":"tests"`) looks in the selected checkout for tests that call the request's method and route. The tab counts the returned matches and links to their lines. **Add to question** opens an editable draft in Ask AI. The lookup itself sends no question and runs no tests. `coverage.cases` has one row for each status that the contract, a status test or the response names:

| Field | Meaning |
| --- | --- |
| `test` | Matched: the file and line of a test that asserts the status. Mesa did not run it |
| `skipped` | Unknown: the only test that asserts the status is skipped or expected to fail |
| `test: null` | Unknown: no matching assertion found. `gap` names the behavior and expected status to verify |
| `check: true` | Executed: the request's own status test passed on the captured response |
| `check: false` | Failed: that status test ran on the captured response and failed |

Mesa reads each test file as text and follows a request to the assertion on its own response: a chained `.expect(422)`, or a later line that checks the variable, such as Jest `expect(res.status)`, pytest `assert r.status_code` and Go `w.Code` or `resp.StatusCode`. It knows client methods (`api.post`), `fetch` and other calls with a `method`, and Go `NewRequest`. Two record numbers in the same place of a route match. Comments count for nothing.

A status stays unknown when Mesa cannot tie it to the request: a route or status built from variables, an assertion in another function (such as a `beforeEach` request or a shared helper), several allowed statuses, Ruby's implicit `response`, or a test switched off by a condition Mesa does not evaluate, which counts as active. Files over 1 MB are not read, and a search over four seconds reports no coverage at all.

The agent is asked not to run repository code. It gets the masked request and response, failing tests, matched references and gaps. When cases are missing it can answer with a task, which you can edit. Repository tests are written and run only by the session that gets the task after **Start test session** or **Send tests to this session**. Their results stay in that session: Mesa does not read them back into the coverage rows.

## Evidence for #1890

| Check | Kind |
| --- | --- |
| CLI cases `api_test_coverage`: rechecks, suggestions, contract proposals, route matching, gaps | Real CLI, Git and files in a fixture home. The captured responses are invented and nothing is sent |
| Unit cases in `investigate/source/tests.rs`: Jest, `fetch`, pytest and Go assertions, scoping to the request, comments, skipped tests | Text only |
| Desktop cases `test coverage`: editing, duplicates, stale replies, contract fallback, coverage rows, approval of a test task in this session and in a new one | Simulated DOM and bridge: all Mesa answers are invented |

Not exercised: a signed-in agent writing or running tests, and the native app window.
