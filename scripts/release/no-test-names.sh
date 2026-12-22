#!/bin/sh
# Fails when the binary given holds the name of a variable that only a test may set.
set -eu
[ -s "$1" ] || { echo "no-test-names: no binary at $1" >&2; exit 1; }
if LC_ALL=C grep -q -a -e MESA_TEST_ "$1"; then
  echo "no-test-names: $1 reads a MESA_TEST_ variable: put it under #[cfg(debug_assertions)]" >&2
  exit 1
fi
