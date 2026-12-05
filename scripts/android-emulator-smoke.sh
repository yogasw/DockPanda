#!/usr/bin/env bash
# Install the DockPanda APK on a running Android emulator, launch it, wait for
# the app and save evidence (screenshot, logcat) in the output directory.
#
#   scripts/android-emulator-smoke.sh <apk> <output dir>
#
# The app counts as running when the system logs that its activity was
# displayed, or when the local API answers GET /health with 204 through
# `adb forward`. A crash, an ANR or a missing process fails the script.
set -uo pipefail

apk=${1:?usage: android-emulator-smoke.sh <apk> <output dir>}
out=${2:?usage: android-emulator-smoke.sh <apk> <output dir>}
package=com.dockpanda.desktop
timeout=${SMOKE_TIMEOUT:-90}
mkdir -p "$out"

adb wait-for-device
adb shell getprop ro.build.version.sdk | tr -d '\r' > "$out/sdk.txt"
adb shell getprop ro.product.cpu.abi | tr -d '\r' > "$out/abi.txt"
echo "emulator: API $(cat "$out/sdk.txt"), ABI $(cat "$out/abi.txt")"

adb logcat -c
adb install -r "$apk" || { echo "::error::APK install failed"; exit 1; }
adb forward tcp:19340 tcp:19340 > /dev/null

started=$(date +%s)
adb shell monkey -p "$package" -c android.intent.category.LAUNCHER 1 > "$out/launch.txt" 2>&1 || true

status=timeout
while (( $(date +%s) - started < timeout )); do
  adb logcat -d > "$out/logcat.txt" 2>&1 || true
  if grep -E "FATAL EXCEPTION|ANR in $package" "$out/logcat.txt" > "$out/failure.txt"; then
    status=crash
    break
  fi
  if grep -E "Displayed $package/" "$out/logcat.txt" > "$out/displayed.txt"; then
    status=displayed
  fi
  if [[ "$(curl --silent --output /dev/null --max-time 2 --write-out '%{http_code}' http://127.0.0.1:19340/health)" == 204 ]]; then
    status=${status/timeout/health}
    [[ $status == displayed ]] && status=displayed+health
    echo health > "$out/health.txt"
  fi
  [[ $status != timeout ]] && break
  sleep 2
done

# Let the first frame settle, then capture evidence.
sleep 5
adb exec-out screencap -p > "$out/screenshot.png" || true
adb logcat -d > "$out/logcat.txt" 2>&1 || true
pidof_app=$(adb shell pidof "$package" | tr -d '\r')
echo "$pidof_app" > "$out/pid.txt"
{
  echo "status=$status"
  echo "elapsed_seconds=$(( $(date +%s) - started ))"
  echo "pid=${pidof_app:-none}"
  echo "displayed=$(cat "$out/displayed.txt" 2>/dev/null | tail -1)"
} | tee "$out/result.txt"

if [[ $status == crash || $status == timeout || -z "$pidof_app" ]]; then
  echo "::error::DockPanda did not stay up on the emulator (status=$status)"
  grep -E "$package|AndroidRuntime" "$out/logcat.txt" | tail -60 || true
  exit 1
fi
echo "DockPanda is running on the emulator (status=$status)"
