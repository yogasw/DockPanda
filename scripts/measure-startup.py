"""Measure DockPanda startup time and memory on a CI runner.

Run it against an installed (or mounted) app on Windows, Linux or macOS:

    python scripts/measure-startup.py --exe <path to dockpanda> --os windows \
        --out perf-windows.json [--summary "$GITHUB_STEP_SUMMARY"]

What it records:

* first launch: the very first launch after install, reported on its own;
* warm launches: N more launches (default 10) with the same data directory,
  reported as median and max;
* for every launch, the time from process spawn to the local API answering
  ``GET /health`` with 204 and to a visible main window;
* total RAM of the app and its WebView helper processes when idle, and with
  two profiles that each show one local fixture page.

The 2 second target applies to the warm median. The script never fails a
job over a missed target: the verdict is written to the JSON and the summary.
Only a crash of the script itself is reported, as a warning.
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

API = "http://127.0.0.1:19340"
FIXTURE = "http://127.0.0.1:19341"
TARGET_MS = 2000
APP_ID = "com.dockpanda.desktop"
# Helper processes that belong to the webviews but are not always children of
# the app (macOS starts WebKit services through launchd).
HELPER_MARKERS = ("msedgewebview2", "webkit", "webprocess", "networkprocess")


def data_dir(os_label: str) -> Path:
    home = Path.home()
    if os_label == "windows":
        return Path(os.environ.get("APPDATA", home / "AppData/Roaming")) / APP_ID
    if os_label == "macos":
        return home / "Library/Application Support" / APP_ID
    return Path(os.environ.get("XDG_DATA_HOME", home / ".local/share")) / APP_ID


def runner_info() -> dict:
    info = {
        "os": os.environ.get("RUNNER_OS") or platform.system(),
        "arch": os.environ.get("RUNNER_ARCH") or platform.machine(),
        "image": os.environ.get("ImageOS", ""),
        "image_version": os.environ.get("ImageVersion", ""),
        "platform": platform.platform(),
        "cpu_count": os.cpu_count(),
        "cpu_model": "",
        "ram_total_mb": None,
    }
    try:
        import psutil

        info["ram_total_mb"] = round(psutil.virtual_memory().total / 2**20)
    except Exception:
        pass
    try:
        if sys.platform == "darwin":
            info["cpu_model"] = subprocess.run(
                ["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True, timeout=10
            ).stdout.strip()
        elif sys.platform.startswith("linux"):
            for line in Path("/proc/cpuinfo").read_text().splitlines():
                if line.startswith("model name"):
                    info["cpu_model"] = line.split(":", 1)[1].strip()
                    break
        else:
            info["cpu_model"] = platform.processor()
    except Exception:
        pass
    return info


# ---- main window probes -----------------------------------------------------

def window_probe(os_label: str):
    """Return a callable pid -> bool (a visible top-level window exists), or None."""
    if os_label == "windows":
        import ctypes
        from ctypes import wintypes

        user32 = ctypes.windll.user32
        callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

        def visible_window(pid: int) -> bool:
            found = []

            @callback_type
            def visit(hwnd, _):
                owner = wintypes.DWORD()
                user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
                if owner.value == pid and user32.IsWindowVisible(hwnd):
                    found.append(hwnd)
                    return False
                return True

            user32.EnumWindows(visit, 0)
            return bool(found)

        return visible_window
    if os_label == "linux":
        def visible_window(pid: int) -> bool:
            try:
                out = subprocess.run(
                    ["xdotool", "search", "--onlyvisible", "--pid", str(pid)],
                    capture_output=True, text=True, timeout=5,
                )
            except (OSError, subprocess.SubprocessError):
                return False
            return out.returncode == 0 and bool(out.stdout.strip())

        try:
            subprocess.run(["xdotool", "--version"], capture_output=True, timeout=5, check=True)
        except (OSError, subprocess.SubprocessError):
            return None
        return visible_window
    if os_label == "macos":
        script = (
            "ObjC.import('CoreGraphics');"
            "var l = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo("
            "$.kCGWindowListOptionOnScreenOnly, 0)));"
            "l.filter(function (w) { return w.kCGWindowOwnerPID == %d && w.kCGWindowLayer == 0; }).length"
        )

        def visible_window(pid: int) -> bool:
            try:
                out = subprocess.run(
                    ["osascript", "-l", "JavaScript", "-e", script % pid],
                    capture_output=True, text=True, timeout=10,
                )
            except (OSError, subprocess.SubprocessError):
                return False
            return out.returncode == 0 and out.stdout.strip() not in ("", "0")

        return visible_window
    return None


# ---- process helpers ---------------------------------------------------------

def helper_pids(psutil, baseline: set[int]) -> list:
    found = []
    for proc in psutil.process_iter(["pid", "name"]):
        name = (proc.info["name"] or "").lower()
        if proc.info["pid"] not in baseline and any(m in name for m in HELPER_MARKERS):
            found.append(proc)
    return found


def process_set(psutil, root, baseline: set[int]) -> list:
    procs = {}
    try:
        procs[root.pid] = root
        for child in root.children(recursive=True):
            procs[child.pid] = child
    except psutil.Error:
        pass
    for proc in helper_pids(psutil, baseline):
        procs.setdefault(proc.pid, proc)
    return list(procs.values())


def sample_memory(psutil, root, baseline: set[int]) -> dict:
    rss = private = 0
    private_known = True
    names: dict[str, int] = {}
    count = 0
    for proc in process_set(psutil, root, baseline):
        try:
            name = proc.name()
            try:
                mem = proc.memory_full_info()
            except (psutil.AccessDenied, OSError):
                # macOS denies USS/PSS for processes we did not start as root
                # (WebKit helpers): count their RSS, private stays unknown.
                mem = proc.memory_info()
        except (psutil.Error, OSError):
            continue
        count += 1
        rss += mem.rss
        value = getattr(mem, "pss", None) or getattr(mem, "uss", None)
        if value is None:
            private_known = False
        else:
            private += value
        names[name] = names.get(name, 0) + (value or mem.rss)
    mb = lambda value: round(value / 2**20, 1)
    return {
        "processes": count,
        "rss_mb": mb(rss),
        "private_mb": mb(private) if private_known else None,
        "private_kind": "pss" if sys.platform.startswith("linux") else "uss",
        "by_process_mb": {k: mb(v) for k, v in sorted(names.items(), key=lambda kv: -kv[1])},
    }


def stop_tree(psutil, root, baseline: set[int]) -> None:
    procs = process_set(psutil, root, baseline)
    for proc in procs:
        try:
            proc.kill()
        except psutil.Error:
            pass
    psutil.wait_procs(procs, timeout=15)
    # The next launch needs the loopback port back.
    for _ in range(40):
        try:
            urllib.request.urlopen(API + "/health", timeout=0.5)
        except (urllib.error.URLError, OSError):
            break
        time.sleep(0.25)
    time.sleep(1)


# ---- one launch ---------------------------------------------------------------

def health_ok() -> bool:
    try:
        with urllib.request.urlopen(API + "/health", timeout=1) as response:
            return response.status == 204
    except urllib.error.HTTPError as error:
        return error.code == 204
    except (urllib.error.URLError, OSError):
        return False


def launch(psutil, exe: str, probe, log_dir: Path, label: str, timeout: float):
    baseline = {p.pid for p in helper_pids(psutil, set())}
    log = open(log_dir / f"{label}.log", "wb")
    started = time.perf_counter()
    child = subprocess.Popen([exe], stdout=log, stderr=subprocess.STDOUT)
    root = psutil.Process(child.pid)
    marks: dict[str, float] = {}
    stop = threading.Event()

    def watch_health():
        while not stop.is_set() and "health_ms" not in marks:
            if health_ok():
                marks["health_ms"] = (time.perf_counter() - started) * 1000
                return
            time.sleep(0.02)

    def watch_window():
        if probe is None:
            return
        while not stop.is_set() and "window_ms" not in marks:
            if probe(child.pid):
                marks["window_ms"] = (time.perf_counter() - started) * 1000
                return
            time.sleep(0.02)

    threads = [threading.Thread(target=watch_health, daemon=True), threading.Thread(target=watch_window, daemon=True)]
    for thread in threads:
        thread.start()
    deadline = started + timeout
    while time.perf_counter() < deadline:
        if child.poll() is not None:
            break
        if "health_ms" in marks and (probe is None or "window_ms" in marks):
            break
        # A probe that never sees a window must not stretch every launch.
        if "health_ms" in marks and time.perf_counter() - started > marks["health_ms"] / 1000 + 10:
            break
        time.sleep(0.05)
    stop.set()
    for thread in threads:
        thread.join(timeout=15)
    exited = child.poll() is not None
    result = {
        "health_ms": round(marks["health_ms"]) if "health_ms" in marks else None,
        "window_ms": round(marks["window_ms"]) if "window_ms" in marks else None,
        "exited_early": exited,
    }
    return result, root, baseline, log


def summarize(values: list[int]) -> dict:
    values = [v for v in values if v is not None]
    if not values:
        return {"n": 0, "median": None, "max": None, "min": None}
    return {
        "n": len(values),
        "median": round(statistics.median(values)),
        "max": max(values),
        "min": min(values),
    }


# ---- two profile memory scenario ----------------------------------------------

def api_call(token: str, method: str, path: str, body: dict | None = None):
    request = urllib.request.Request(
        API + path,
        data=json.dumps(body).encode() if body is not None else None,
        method=method,
        headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=20) as response:
        raw = response.read()
        return json.loads(raw) if raw else {}


def memory_scenarios(psutil, args, probe, workdir: Path, log_dir: Path) -> dict:
    out: dict = {}
    result, root, baseline, log = launch(psutil, args.exe, probe, log_dir, "memory", args.timeout)
    fixture = None
    try:
        if result["health_ms"] is None:
            out["error"] = "the app did not answer /health for the memory run"
            return out
        time.sleep(args.settle)
        out["idle"] = sample_memory(psutil, root, baseline)

        token_file = Path(args.data_dir) / "api-token"
        token = token_file.read_text().strip()
        proofs = workdir / "proofs"
        fixture_script = Path(__file__).with_name("profile-smoke-fixture.py")
        fixture = subprocess.Popen(
            [sys.executable, str(fixture_script), str(proofs)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        for _ in range(60):
            try:
                urllib.request.urlopen(FIXTURE + "/health", timeout=1)
                break
            except (urllib.error.URLError, OSError):
                time.sleep(0.5)
        for name in ("personal", "work"):
            profile = f"perf-{name}"
            api_call(token, "POST", "/v1/profiles", {"name": profile})
            api_call(token, "POST", "/v1/windows", {"url": f"{FIXTURE}/seed/{name}", "profile": profile})
        for name in ("personal", "work"):
            proof = proofs / f"seed-{name}.txt"
            for _ in range(60):
                if proof.exists():
                    break
                time.sleep(0.5)
            else:
                out["error"] = f"the webview for {name} never loaded the fixture page"
        time.sleep(args.settle)
        out["two_profiles"] = sample_memory(psutil, root, baseline)
    except Exception as error:  # keep what was measured so far
        out["error"] = f"{type(error).__name__}: {error}"
    finally:
        if fixture is not None:
            fixture.kill()
        stop_tree(psutil, root, baseline)
        log.close()
    return out


# ---- report -------------------------------------------------------------------

def markdown(report: dict) -> str:
    runner = report["runner"]
    warm = report["warm"]
    verdict = report["result"]
    lines = [
        f"### Startup and memory: {report['os']}",
        "",
        f"Runner: `{runner['os']} {runner['arch']}`, image `{runner['image'] or 'n/a'}` "
        f"`{runner['image_version'] or ''}`, {runner['cpu_count']} vCPU "
        f"({runner['cpu_model'] or 'unknown CPU'}), {runner['ram_total_mb']} MB RAM. App version `{report['version']}`.",
        "",
        "| Launch | To /health 204 | To main window |",
        "|---|---|---|",
    ]
    fmt = lambda v: "n/a" if v is None else f"{v} ms"
    first = report["first_launch"]
    lines.append(f"| First after install | {fmt(first['health_ms'])} | {fmt(first['window_ms'])} |")
    lines.append(f"| Warm median ({warm['health']['n']} runs) | {fmt(warm['health']['median'])} | {fmt(warm['window']['median'])} |")
    lines.append(f"| Warm max | {fmt(warm['health']['max'])} | {fmt(warm['window']['max'])} |")
    lines.append(f"| Warm min | {fmt(warm['health']['min'])} | {fmt(warm['window']['min'])} |")
    lines += ["", "| RAM (app + WebView processes) | Processes | RSS | Private |", "|---|---|---|---|"]
    memory = report["memory"]
    for key, title in (("idle", "Idle"), ("two_profiles", "Two profiles, one local page each")):
        sample = memory.get(key)
        if sample:
            private = "n/a" if sample["private_mb"] is None else f"{sample['private_mb']} MB ({sample['private_kind']})"
            lines.append(f"| {title} | {sample['processes']} | {sample['rss_mb']} MB | {private} |")
        else:
            lines.append(f"| {title} | n/a | n/a | n/a |")
    if memory.get("error"):
        lines += ["", f"Memory run problem: {memory['error']}"]
    lines += [
        "",
        f"**Target:** warm median of {verdict['metric']} at most {TARGET_MS} ms: "
        f"**{verdict['status'].upper()}**"
        + (f" ({verdict['median_ms']} ms)" if verdict["median_ms"] is not None else ""),
        "",
        "The target is reported only; it never fails the job.",
    ]
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--exe", required=True, help="path to the installed dockpanda executable")
    parser.add_argument("--os", dest="os_label", choices=("windows", "linux", "macos"), required=True)
    parser.add_argument("--out", required=True, help="JSON output file")
    parser.add_argument("--summary", default=os.environ.get("GITHUB_STEP_SUMMARY"), help="markdown file to append to")
    parser.add_argument("--runs", type=int, default=10, help="warm launches after the first one")
    parser.add_argument("--timeout", type=float, default=60, help="seconds to wait for one launch")
    parser.add_argument("--settle", type=float, default=8, help="seconds to let memory settle before sampling")
    parser.add_argument("--version", default="", help="app version for the report")
    parser.add_argument("--data-dir", default=None, help="app data directory (default: per OS)")
    parser.add_argument("--no-window-probe", action="store_true", help="skip main window detection")
    args = parser.parse_args()
    args.data_dir = args.data_dir or str(data_dir(args.os_label))

    try:
        import psutil
    except ImportError:
        print("::warning::psutil is not installed; skipping the startup measurement")
        return 0

    probe = None if args.no_window_probe else window_probe(args.os_label)
    workdir = Path(tempfile.mkdtemp(prefix="dockpanda-perf-"))
    log_dir = workdir / "logs"
    log_dir.mkdir()
    report = {
        "schema": 1,
        "os": args.os_label,
        "version": args.version or os.environ.get("DOCKPANDA_VERSION", ""),
        "runner": runner_info(),
        "target_ms": TARGET_MS,
        "window_probe": probe is not None,
        "first_launch": None,
        "warm": None,
        "memory": {},
        "result": None,
    }
    try:
        runs = []
        for index in range(args.runs + 1):
            label = "first" if index == 0 else f"warm-{index}"
            result, root, baseline, log = launch(psutil, args.exe, probe, log_dir, label, args.timeout)
            stop_tree(psutil, root, baseline)
            log.close()
            print(f"{label}: {result}")
            if index == 0:
                report["first_launch"] = result
            else:
                runs.append(result)
        report["warm"] = {
            "runs": runs,
            "health": summarize([r["health_ms"] for r in runs]),
            "window": summarize([r["window_ms"] for r in runs]),
        }
        report["memory"] = memory_scenarios(psutil, args, probe, workdir, log_dir)
    except Exception as error:
        print(f"::warning::startup measurement stopped early: {type(error).__name__}: {error}")
        report["error"] = f"{type(error).__name__}: {error}"
        report["first_launch"] = report["first_launch"] or {"health_ms": None, "window_ms": None, "exited_early": True}
        report["warm"] = report["warm"] or {
            "runs": [], "health": summarize([]), "window": summarize([]),
        }

    window_median = report["warm"]["window"]["median"]
    health_median = report["warm"]["health"]["median"]
    metric, median = ("main window", window_median) if window_median is not None else ("/health", health_median)
    report["result"] = {
        "metric": metric,
        "median_ms": median,
        "status": "unknown" if median is None else ("pass" if median <= TARGET_MS else "fail"),
    }
    Path(args.out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    text = markdown(report)
    print(text)
    if args.summary:
        with open(args.summary, "a", encoding="utf-8") as handle:
            handle.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
