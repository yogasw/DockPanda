# Startup, memory and device checks in CI

Three checks run on real platforms and report numbers or screenshots without failing the build on a missed target.

## Startup time and memory

The installed-app smoke steps (Windows MSI, Linux DEB, macOS DMG) run `scripts/measure-startup.py` right after the package is installed or mounted, before the functional smoke test:

- **First launch** after install is measured on its own.
- **Ten warm launches** follow. For each launch the script records the time from process spawn to `GET /health` answering 204 and to a visible main window, then reports median and maximum.
- **Memory** is the total of the app and its WebView helper processes, sampled when idle and again with two profiles that each show one local fixture page. RSS is summed as is; the private figure (PSS on Linux, USS elsewhere) avoids counting shared pages twice.

The pass/fail verdict compares the warm median of the main window time with the 2000 ms target. It is written to the report and never fails the job.

Where to find results:

- the job's step summary has a markdown table with the runner image, vCPU count, CPU model and RAM;
- the `perf-windows`, `perf-linux` and `perf-macos` artifacts hold the raw JSON.

Limits to keep in mind:

- A shared runner is slower and noisier than a user machine. The numbers show regressions and the order of magnitude, not what a laptop will see.
- Window detection uses `EnumWindows` on Windows, `xdotool` on Linux (virtual display) and the window list on macOS. macOS checks the window about every 200 ms because each query starts a script host, so its window time is coarse. If a probe cannot see a window, the report falls back to the `/health` time.
- The Windows script runs after `--version`, so the executable is already in the file cache for the first launch. The Linux and macOS steps behave the same way.

## Android emulator

The `android-emulator` job builds an x86_64 debug APK, boots an API 34 `google_apis` x86_64 emulator with `reactivecircus/android-emulator-runner` (pinned by full commit SHA), installs the APK, launches it and waits until the system reports the activity as displayed or the local API answers `/health`. It then takes a screenshot and uploads it with the logcat:

- `dockpanda-android-x86_64`: the APK;
- `android-emulator-evidence`: `screenshot.png`, `logcat.txt`, `result.txt`.

A crash, an ANR or a missing process fails the job. The emulator is not accelerated on Linux without KVM, so the job opens `/dev/kvm` first.
