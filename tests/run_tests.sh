#!/usr/bin/env bash
# Runs sim tests, lint, perf. Usage: tests/run_tests.sh [--quick] (quick skips perf)
cd "$(dirname "$0")/.." || exit 2
declare -a names results
run() { local n=$1; shift; echo "=== $n"; if "$@"; then results+=(PASS); else results+=(FAIL); fi; names+=("$n"); }
run sim  node --test tests/sim.test.js
run lint bash tests/lint.sh
[ "$1" = "--quick" ] || run perf bash tests/perf.sh
echo; echo "=== summary"
rc=0
for i in "${!names[@]}"; do printf '%-6s %s\n' "${names[$i]}" "${results[$i]}"; [ "${results[$i]}" = PASS ] || rc=1; done
exit $rc
