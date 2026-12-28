#!/usr/bin/env bash
# The shell `scripts/gate-run.sh` hands to `just`: runs a recipe line as `sh` would and
# notes a failed line's recipe and exit code in `$OAG_GATE_RED`. `[parallel]` recipes run to
# their end after one has failed, and `just` names the failed one only then.
#
# `just` calls it as `-cu LINE RECIPE [ARGS...]` (`set positional-arguments`). A test recipe
# is not noted: its failure is the test run's own to end. A recipe that is a script of its
# own (`#!`) never comes through here. A line with just's `-` prefix would be noted although
# it may fail: `just check-gate-run` refuses one in a gate recipe.
sh "$@"
rc=$?
case "${3:-}" in
    '' | test | test-*) ;;
    *) [ "$rc" -ne 0 ] && [ -n "${OAG_GATE_RED:-}" ] && echo "$3 $rc" >>"$OAG_GATE_RED" ;;
esac
exit "$rc"
