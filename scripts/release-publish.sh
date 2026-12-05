#!/usr/bin/env bash
set -euo pipefail

: "${VERSION:?Missing release version}" "${RUN:?Missing artifact run}" "${GITHUB_REPOSITORY:?Missing repository}"
tag="v$VERSION"
head=$(git rev-parse HEAD)
if git rev-parse --verify "refs/tags/$tag^{commit}" >/dev/null 2>&1; then
  test "$(git rev-parse "refs/tags/$tag^{commit}")" = "$head"
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
assets=()
mkdir "$work/assets"
# Platforms come from scripts/ci-targets.sh (DOCKPANDA_RELEASE_TARGETS, else
# .github/build-targets, else all); only these ship, and the SDK always does.
mapfile -t targets < <(bash scripts/ci-targets.sh release | grep -Ex 'windows|linux|macos|android' || true)
for target in "${targets[@]}" sdk; do
  bundle="$work/$target"
  gh run download "$RUN" --name "dockpanda-$target" --dir "$bundle"
  test -s "$bundle/SHA256SUMS"
  (cd "$bundle" && sha256sum --check --strict SHA256SUMS)
  manifest="$work/assets/SHA256SUMS-$target"
  while read -r sum relative; do
    relative=${relative#\*}
    relative=${relative#./}
    [[ "$sum" =~ ^[0-9a-f]{64}$ && "$relative" != /* && "/$relative/" != *"/../"* ]]
    name=$(basename "$relative")
    destination="$work/assets/$name"
    test ! -e "$destination"
    cp "$bundle/$relative" "$destination"
    assets+=("$destination")
    printf '%s  %s\n' "$sum" "$name" >> "$manifest"
  done < "$bundle/SHA256SUMS"
  test -s "$manifest"
  assets+=("$manifest")

done

draft=$(gh release view "$tag" --json isDraft --jq .isDraft 2>/dev/null || true)
if [[ $draft != false ]]; then
  if [[ -z $draft ]]; then
    previous=$(git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude "$tag" HEAD^ 2>/dev/null || true)
    frozen=$(git log --format='%(trailers:key=Develop-Head,valueonly)' -n 1 --grep='^Develop-Head:' HEAD)
    [[ $frozen =~ ^[a-f0-9]{40}$ ]]
    git fetch origin develop
    if [[ -n $previous ]]; then
      base=$(git log --format='%(trailers:key=Develop-Head,valueonly)' -n 1 --grep='^Develop-Head:' "$previous")
    else
      base=$(git rev-list --max-parents=0 "$frozen")
    fi
    [[ $base =~ ^[a-f0-9]{40}$ ]]
    {
      printf '## %s (%s)\n\n' "$tag" "$(date -u +%F)"
      python3 scripts/release-notes.py "$base" "$frozen" "$GITHUB_REPOSITORY" --resolve-prs
      if [[ -n $previous ]]; then
        printf '\n[Compare changes](https://github.com/%s/compare/%s...%s)\n' "$GITHUB_REPOSITORY" "$previous" "$tag"
      fi
      printf '\n### Opening DockPanda on macOS\n\nThe app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:\n\n```sh\nxattr -d com.apple.quarantine /Applications/DockPanda.app\n```\n\nSee the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).\n'
    } > "$work/notes.md"
    gh release create "$tag" --target "$head" --title "$tag" --notes-file "$work/notes.md" --draft
  fi
  gh release upload "$tag" --clobber "${assets[@]}"
fi

for asset in "${assets[@]}"; do
  name=$(basename "$asset")
  gh release download "$tag" --pattern "$name" --clobber --output "$work/verified"
  cmp "$asset" "$work/verified"
done
if [[ $draft != false ]]; then
  gh release edit "$tag" --draft=false
fi
gh release view "$tag" --json url --jq .url
