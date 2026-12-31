#!/bin/sh
# Runs a Postman collection in a CI job: import it, run it against a service, keep a JUnit file and
# fail the job when a check fails. Mesa's own CI runs this as written (scripts/verify.sh).
# usage: run.sh [path of mesa]
set -eu
mesa=${1:-mesa}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
# A home of its own, so nothing on this machine is read or changed.
export HOME="$work"
python3 "$here/service.py" >"$work/port" &
service=$!
trap 'kill $service; rm -rf "$work"' EXIT
until [ -s "$work/port" ]; do sleep 0.1; done
host="http://127.0.0.1:$(cat "$work/port")"

"$mesa" api import --json <"$here/collection.json" >"$work/import.json"
plan() {
  jq --arg host "$1" '{collection: .data.collections[0], bail: true,
    variables: [{key: "host", value: $host, enabled: true, description: ""}]}' "$work/import.json"
}

plan "$host" | "$mesa" api run --json >"$work/run.json"
jq .data "$work/run.json" | "$mesa" api report junit --json | jq -r .data.text >"${JUNIT_FILE:-$work/junit.xml}"
jq -r '"passed \(.data.steps | length) steps, \([.data.steps[].outcomes[]] | length) checks"' "$work/run.json"

# The other half of the promise: a service that is gone fails the job.
if plan "http://127.0.0.1:1" | "$mesa" api run --json >"$work/failed.json"; then
  echo "a run without a service passed" >&2
  exit 1
fi
jq -r '"without the service: \(.data.state)"' "$work/failed.json"
