#!/usr/bin/env python3
"""Synchronize version consumers in an isolated build checkout."""

import json
import re
from pathlib import Path

root = Path(__file__).resolve().parent.parent
version = (root / "VERSION").read_text().strip()
if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", version, re.ASCII):
    raise SystemExit("VERSION must be a stable SemVer")

cargo = root / "Cargo.toml"
source = cargo.read_text()
staged, count = re.subn(
    r'(?m)^(\[workspace\.package\]\s*\nversion\s*=\s*")[^"]+(")',
    lambda match: f"{match[1]}{version}{match[2]}",
    source,
)
if count != 1:
    raise SystemExit("Expected one workspace package version")
if staged != source:
    cargo.write_text(staged)

lock = root / "Cargo.lock"
source = lock.read_text()
staged = re.sub(
    r'(?m)^(\[\[package\]\]\nname = "(?:dockpanda-core|dockpanda-api|dockpanda-native|dockpanda-host|xtask)"\nversion = ")[^"]+(")',
    lambda match: f"{match[1]}{version}{match[2]}",
    source,
)
if staged != source:
    lock.write_text(staged)

for path in ("crates/dockpanda-host/tauri.conf.json", "sdk/package.json", "sdk/package-lock.json"):
    file = root / path
    data = json.loads(file.read_text())
    if data.get("version") == version and (
        not path.endswith("package-lock.json") or data["packages"][""]["version"] == version
    ):
        continue
    data["version"] = version
    if path.endswith("package-lock.json"):
        data["packages"][""]["version"] = version
    file.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
