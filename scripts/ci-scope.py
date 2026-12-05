#!/usr/bin/env python3
"""Decides which CI jobs a pull request needs from the files it changes.

usage: git diff --name-only BASE HEAD | python3 scripts/ci-scope.py

Prints `need=<words>` (a subset of: rust sdk ux windows linux macos android emulator ios) and `workflows=<files>` (changed workflow files, to be parsed). Every file
adds the jobs of the first rule it matches; a file no rule matches adds nothing; only the
build inputs listed in the last rule add every job.
Rules are documented in docs/project/ci-scope.md; keep both in step.
"""
import re
import sys

TESTS = {"rust", "sdk", "ux"}  # the parts of the verify job
ALL = {"windows", "linux", "macos", "android", "emulator", "ios"} | TESTS
DESKTOP = {"windows", "linux", "macos"}
MOBILE = {"android", "emulator", "ios"}

RULES = [
    # Nothing to build or test.
    (r"^(docs/.+|.+\.md|LICENSE|\.gitignore|VERSION)$", set()),
    (r"^\.github/workflows/[^/]+\.ya?ml$", set()),
    (r"^\.github/build-targets$", set()),
    # Front end, SDK, contracts and their tests: tests only, no platform build.
    (r"^shells/", {"ux"}),
    (r"^tests/", {"ux"}),
    (r"^sdk/", {"sdk"}),
    (r"^examples/", {"sdk"}),
    (r"^contracts/", {"rust", "sdk"}),  # fixtures replay in the API and the SDK
    (r"^skills/", set()),
    (r"^scripts/release-.+$", set()),
    # Platform specific code.
    (r"^crates/dockpanda-native/", {"windows", "linux"}),
    (r"^crates/dockpanda-host/src/mobile\.rs$", MOBILE),
    (r"^crates/dockpanda-host/gen/", {"android", "emulator"}),
    (r"^(scripts/(build-android-apk|android-emulator-smoke)\.sh|\.github/gradle/.+)$", {"android", "emulator"}),
    (r"^crates/dockpanda-host/src/(desktop|window_control|native_panels|extensions|updater)\.rs$", DESKTOP),
    (r"^scripts/windows-installer-smoke\.ps1$", {"windows"}),
    (r"^scripts/(measure-startup|profile-smoke-fixture)\.py$", DESKTOP),
    # Everything that feeds the Rust build touches every platform.
    (r"^(crates/|xtask/|\.cargo/|Cargo\.(toml|lock)$|rust-toolchain\.toml$|scripts/stage-version\.py$)", ALL),
]


def need_for(path):
    for pattern, jobs in RULES:
        if re.search(pattern, path):
            return jobs
    return set()  # not part of any build or test


def main():
    files = [line.strip() for line in sys.stdin if line.strip()]
    need = set()
    for path in files:
        need |= need_for(path)
    workflows = [p for p in files if re.match(r"^\.github/workflows/[^/]+\.ya?ml$", p)]
    print("need=" + " ".join(sorted(need)))
    print("workflows=" + " ".join(workflows))


if __name__ == "__main__":
    main()
