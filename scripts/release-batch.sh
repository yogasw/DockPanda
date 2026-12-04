#!/usr/bin/env bash
# Run in a clean checkout of the master commit onto which the batch is staged.
set -euo pipefail

if (( $# != 2 )); then
  echo "Usage: release-batch.sh <previous-develop-sha|initial> <develop-head>" >&2
  exit 2
fi

if [[ -n $(git status --porcelain) ]]; then
  echo "Start from a clean promotion checkout." >&2
  exit 1
fi

develop_head=$(git rev-parse --verify "$2^{commit}")
if [[ $1 == initial ]]; then
  previous_tree=$(git hash-object -t tree -w /dev/null)
else
  previous_tree=$(git rev-parse --verify "$1^{commit}")
  git merge-base --is-ancestor "$previous_tree" "$develop_head"
fi

version=$(git show "$develop_head:VERSION")
if [[ ! $version =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
  echo "VERSION must be a stable SemVer." >&2
  exit 1
fi

if git cat-file -e HEAD:VERSION 2>/dev/null; then
  old_version=$(git show HEAD:VERSION)
  if [[ $old_version == "$version" || $(sort -V <<< "$old_version"$'\n'"$version" | tail -1) != "$version" ]]; then
    echo "VERSION must increase from $old_version." >&2
    exit 1
  fi
fi

git diff --binary "$previous_tree" "$develop_head" | git apply --3way --index
git commit -m "release: v$version" -m "Develop-Head: $develop_head"
