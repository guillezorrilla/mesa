#!/bin/sh
# Release is one serialized workflow for both channels and every branch. Reserve a
# range above the old commit counts. A rerun retains the original number.
set -eu
case "${GITHUB_REF:-}" in
  refs/tags/v*)
    case ${GITHUB_RUN_NUMBER:-} in ''|*[!0-9]*|0*) exit 1 ;; esac
    echo "$((100000 + GITHUB_RUN_NUMBER))"
    ;;
  *) git rev-list --count HEAD ;;
esac
