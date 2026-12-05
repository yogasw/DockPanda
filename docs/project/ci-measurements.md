# Startup, memory and device checks in CI

Three checks run on real platforms and report numbers or screenshots without failing the build on a missed target.

## Startup time and memory

The installed-app smoke steps (Windows MSI, Linux DEB, macOS DMG) run `scripts/measure-startup.py` right after the package is installed or mounted, before the functional smoke test:

- **First launch** after install is measured on its own.
- **Ten warm launches** follow. For each launch the script records the time from process spawn to a visible main window, then reports median and maximum.
- **Memory** is the total of the app and its WebView helper processes, sampled when idle (the earlier two-profile scenario needed the removed local server). RSS is summed as is; the private figure (PSS on Linux, USS elsewhere) avoids counting shared pages twice.

The pass/fail verdict compares the warm median of the main window time with the 2000 ms target. It is written to the report and never fails the job.

Where to find results:

- the job's step summary has a markdown table with the runner image, vCPU count, CPU model and RAM;
- the `perf-windows`, `perf-linux` and `perf-macos` artifacts hold the raw JSON.

Limits to keep in mind:

- A shared runner is slower and noisier than a user machine. The numbers show regressions and the order of magnitude, not what a laptop will see.
- Window detection uses `EnumWindows` on Windows, `xdotool` on Linux (virtual display) and the window list on macOS. macOS checks the window about every 200 ms because each query starts a script host, so its window time is coarse. If a probe cannot see a window, the launch counts as started when the process is still running after a few seconds, and its window time is left empty.
- The Windows script runs after `--version`, so the executable is already in the file cache for the first launch. The Linux and macOS steps behave the same way.

## Android emulator

The `android-emulator` job builds an x86_64 debug APK, boots an API 34 `google_apis` x86_64 emulator with `reactivecircus/android-emulator-runner` (pinned by full commit SHA), installs the APK, launches it and waits until the system reports the activity as displayed. It then takes a screenshot and uploads it with the logcat:

- `dockpanda-android-x86_64`: the APK;
- `android-emulator-evidence`: `screenshot.png`, `logcat.txt`, `result.txt`.

A crash, an ANR or a missing process fails the job. The emulator is not accelerated on Linux without KVM, so the job opens `/dev/kvm` first.

## Latest results

These numbers come from a run before the local server was removed; the `/health` and two-profile columns are measured with the old method and are no longer produced.

From [pr-check run 47446631068](https://github.com/yogasw/DockPanda/actions/runs/47446631068) on GitHub-hosted runners (Windows `windows-latest`, Linux `ubuntu-24.04`, macOS `macos-15`), installed packages, 10 warm launches each.

| OS | First launch → main window | Warm median → main window | Warm median → API `/health` (old method) | RAM idle (RSS) | RAM, two profiles (RSS) (old method) |
|---|---|---|---|---|---|
| Windows | 167 ms | **24 ms** | 506 ms | 312.8 MB (7 processes) | 646.6 MB (14 processes) |
| Linux | 165 ms | **51 ms** | 84 ms | 341.5 MB (3 processes) | 754.0 MB (7 processes) |
| macOS | 1533 ms | **362 ms** | 260 ms | not captured in this run | not captured in this run |

All three meet the warm-start target of 2 s or less. macOS memory read 0 because the OS refuses detailed memory info for the WebKit helper processes; the script now falls back to RSS, so the next run records it.

### Android emulator

The x86_64 APK installs and starts on an API 34 emulator: `MainActivity` is displayed after **2.9 s** (the earlier run also saw the local health check, `status=displayed+health`, which no longer exists). Screenshot and logcat are attached to the run as `android-emulator-evidence`.
