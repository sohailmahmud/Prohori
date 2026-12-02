#!/usr/bin/env python3
"""Check locked dependencies against the OSV.dev vulnerability database.

Covers Cargo.lock (crates.io, including RustSec advisories) and pubspec.lock
files (pub.dev). Sends only package names and versions. Exit code 1 if any
known vulnerability affects a locked version.

Usage: scripts/osv_scan.py [--json]
"""
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
API = "https://api.osv.dev/v1/querybatch"


def cargo_packages(lock: Path):
    pkgs, name, version, source = [], None, None, None
    for line in lock.read_text().splitlines() + ["[[package]]"]:
        if line.startswith("[[package]]"):
            if name and version and source and "crates.io" in source:
                pkgs.append(("crates.io", name, version))
            name = version = source = None
        elif m := re.match(r'name = "(.+)"', line):
            name = m.group(1)
        elif m := re.match(r'version = "(.+)"', line):
            version = m.group(1)
        elif m := re.match(r'source = "(.+)"', line):
            source = m.group(1)
    return pkgs


def pub_packages(lock: Path):
    pkgs, current, hosted = [], None, False
    for line in lock.read_text().splitlines():
        if m := re.match(r"^  ([A-Za-z0-9_]+):\s*$", line):
            current, hosted = m.group(1), False
        elif re.match(r'^    source: hosted', line):
            hosted = True
        elif (m := re.match(r'^    version: "(.+)"', line)) and current and hosted:
            pkgs.append(("Pub", current, m.group(1)))
    return pkgs


def main() -> int:
    pkgs = cargo_packages(ROOT / "Cargo.lock")
    for lock in ROOT.glob("apps/**/pubspec.lock"):
        pkgs += pub_packages(lock)
    pkgs = sorted(set(pkgs))
    found = []
    for i in range(0, len(pkgs), 500):
        chunk = pkgs[i : i + 500]
        body = json.dumps(
            {"queries": [{"package": {"ecosystem": e, "name": n}, "version": v} for e, n, v in chunk]}
        ).encode()
        req = urllib.request.Request(API, data=body, headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=60) as r:
            results = json.load(r)["results"]
        for (eco, name, ver), res in zip(chunk, results):
            for v in res.get("vulns", []):
                found.append({"ecosystem": eco, "package": name, "version": ver, "id": v["id"]})
    if "--json" in sys.argv:
        print(json.dumps({"scanned": len(pkgs), "vulnerabilities": found}, indent=2))
    else:
        print(f"Scanned {len(pkgs)} locked packages "
              f"({sum(1 for p in pkgs if p[0] == 'crates.io')} crates, {sum(1 for p in pkgs if p[0] == 'Pub')} pub).")
        for f in found:
            print(f"  VULNERABLE {f['ecosystem']} {f['package']} {f['version']}: {f['id']}")
        if not found:
            print("No known vulnerabilities in locked versions.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
