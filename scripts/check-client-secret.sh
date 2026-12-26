#!/bin/sh
# Fails when a tracked file holds a Google client secret, by the form Google gives one: Mesa's own is
# in released builds alone (ADR-0046).
set -eu
cd "$(dirname "$0")/.."
found=$(git grep -lE 'GOCSPX-[A-Za-z0-9_-]{8}' || [ $? = 1 ])
[ -z "$found" ] || { echo "check-client-secret: a Google client secret is in: $found" >&2; exit 1; }
