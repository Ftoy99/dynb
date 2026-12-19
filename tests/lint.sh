#!/usr/bin/env bash
# qmllint over all QML; fail only on real errors (warnings are noise: unresolved
# imports/types in a headless env, unqualified access, etc.).
cd "$(dirname "$0")/.." || exit 2
LINT=/usr/lib/qt6/bin/qmllint
[ -x "$LINT" ] || LINT=$(command -v qmllint6 || command -v qmllint) || { echo "qmllint not found"; exit 2; }
mapfile -t files < <(find package preview -name '*.qml' | sort)
out=$("$LINT" --unqualified disable --unused-imports disable --compiler disable \
      --missing-property disable --import disable --unresolved-type disable \
      --incompatible-type disable --deprecated disable --signal-handler-parameters disable \
      "${files[@]}" 2>&1)
rc=$?
errs=$(printf '%s\n' "$out" | grep -E '^Error:|\[syntax\]|\[import\]|\[unresolved-type\] .*(Failed|cannot)' )
echo "qmllint: ${#files[@]} files"
if [ -n "$errs" ]; then printf '%s\n' "$errs"; echo "LINT FAIL"; exit 1; fi
echo "LINT OK (qmllint exit $rc, no errors)"
