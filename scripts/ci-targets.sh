#!/usr/bin/env bash
# Prints the platforms CI builds, one per line.
#   usage: scripts/ci-targets.sh pr|release
# Source, first match wins:
#   1. the repository variable DOCKPANDA_PR_TARGETS (pull requests) or
#      DOCKPANDA_RELEASE_TARGETS (release and candidate builds), passed as an
#      environment variable of the same name; words separated by spaces or commas
#   2. .github/build-targets
#   3. everything
# Words: windows linux macos android ios emulator, `all`, and `!name` to remove
# one (for example `all !ios`). `emulator` is the Android emulator smoke test;
# it follows `android` when the list comes from the file or the default.
set -euo pipefail

mode=${1:-pr}
all=(windows linux macos android ios emulator)
case "$mode" in
  pr) raw=${DOCKPANDA_PR_TARGETS:-} ;;
  release) raw=${DOCKPANDA_RELEASE_TARGETS:-} ;;
  *) echo "usage: $0 pr|release" >&2; exit 2 ;;
esac

declare -A on=()
if [[ -n "${raw//[[:space:],]/}" ]]; then
  words=${raw//,/ }
  # A list of only `!name` words starts from everything.
  if ! grep -qE '(^|[[:space:]])[^![:space:]]' <<< "$words"; then for t in "${all[@]}"; do on[$t]=1; done; fi
  for w in $words; do
    case "$w" in
      all) for t in "${all[@]}"; do on[$t]=1; done ;;
      '!'*) unset "on[${w#!}]" ;;
      windows|linux|macos|android|ios|emulator) on[$w]=1 ;;
      *) echo "::warning::Unknown CI target '$w' ignored." >&2 ;;
    esac
  done
else
  if [[ -f .github/build-targets ]]; then
    while read -r w; do
      case "$w" in windows|linux|macos|android|ios) on[$w]=1 ;; esac
    done < <(sed -e 's/#.*//' -e 's/[[:space:]]//g' .github/build-targets | grep -v '^$' || true)
  else
    for t in "${all[@]}"; do on[$t]=1; done
  fi
  [[ -n "${on[android]:-}" ]] && on[emulator]=1
fi
for t in "${all[@]}"; do [[ -n "${on[$t]:-}" ]] && echo "$t"; done
exit 0
