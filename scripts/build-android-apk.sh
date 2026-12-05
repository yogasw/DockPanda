#!/usr/bin/env bash
# Build one debug-signed DockPanda APK for a single Android ABI and copy it
# into $RUNNER_TEMP/<output dir name>, named like the desktop packages.
#
#   scripts/build-android-apk.sh <tauri target> <file label> <output dir name>
#   scripts/build-android-apk.sh aarch64 android-arm64 apk
#
# Needs the CI environment: TAURI_CLI_VERSION, RUNNER_TEMP, GITHUB_WORKSPACE,
# ANDROID_NDK_LATEST_HOME, JDK 17, Node and the Rust Android targets.
set -euo pipefail

target=${1:?tauri target (aarch64, x86_64, ...)}
label=${2:?file label, for example android-arm64}
dir=${3:?output directory name below RUNNER_TEMP}

cd "$GITHUB_WORKSPACE/crates/dockpanda-host"
export NDK_HOME="$ANDROID_NDK_LATEST_HOME"
mkdir -p "$HOME/.gradle/init.d"
cp "$GITHUB_WORKSPACE/.github/gradle/central-mirror.gradle" "$HOME/.gradle/init.d/"
# Gradle calls back into the CLI through `npm run tauri`, so the
# CLI needs a local package.json here (created in CI only).
printf '{"private":true,"scripts":{"tauri":"tauri"},"devDependencies":{"@tauri-apps/cli":"%s"}}\n' "$TAURI_CLI_VERSION" > package.json
npm install --no-audit --no-fund
npm run tauri -- android init --ci
# Maven Central rate-limits shared runners now and then (HTTP 429);
# try again with a pause instead of failing the whole check.
for attempt in 1 2 3 4; do
  if npm run tauri -- android build --ci --debug --apk --target "$target"; then break; fi
  if [[ $attempt == 4 ]]; then exit 1; fi
  echo "::warning::Android build attempt $attempt failed, retrying in $((attempt * 45))s"
  sleep $((attempt * 45))
done
# One installable APK (debug-signed until a release keystore is
# configured), named like the desktop packages.
apk=$(find gen/android -name '*.apk' -path '*universal*' -print -quit)
apk=${apk:-$(find gen/android -name '*.apk' -print -quit)}
test -n "$apk"
mkdir -p "$RUNNER_TEMP/$dir"
cp "$apk" "$RUNNER_TEMP/$dir/DockPanda_$(cat ../../VERSION)_$label.apk"
(cd "$RUNNER_TEMP/$dir" && sha256sum ./*.apk > SHA256SUMS)
