#!/usr/bin/env python3
"""Rewrites the crate part of THIRD_PARTY_NOTICES.md from Cargo.lock.

Run it after a dependency change; the crates must be downloaded already. The
text above the marker line is written by hand. License texts come from each
crate, or from scripts/licenses when a crate has none.
"""

import json
import os
import re
import subprocess
import sys

TARGETS = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"]
MARKER = "<!-- Below: written by scripts/notices.py -->\n"
# Crates without a license file: first part of the name, file with the text
# from the crate's repository.
MISSING = {
    "accesskit": "accesskit.txt",
    "block2": "objc2.txt",
    "clipboard-win": "clipboard-win.txt",
    "dasp_sample": "dasp_sample.txt",
    "dispatch2": "objc2.txt",
    "lyon": "lyon.txt",
    "objc2": "objc2.txt",
    "taffy": "taffy.txt",
}
SLINT = "LicenseRef-Slint-Royalty-free-2.0"

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def cargo(*arguments):
    command = ["cargo", *arguments, "--locked", "--offline"]
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def shipped():
    """(name, version) of every crate that is part of a release binary."""
    found = set()
    for target in TARGETS:
        tree = cargo("tree", "--target", target, "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
        for line in tree.splitlines():
            name, version = line.split()[:2]
            found.add((name, version.removeprefix("v")))
    return sorted(crate for crate in found if crate[0] != "mindskiboard")


def read(path):
    with open(path, encoding="utf-8", errors="replace") as file:
        return file.read()


def texts(name, license, folder):
    """The license texts that apply to a crate."""
    if SLINT in license:
        return [read(os.path.join(folder, "LICENSES", SLINT + ".md"))]
    files = []
    for entry in sorted(os.listdir(folder)):
        path = os.path.join(folder, entry)
        if entry == "LICENSES":
            files += [os.path.join(path, file) for file in sorted(os.listdir(path))]
        elif re.match(r"(un)?licen[cs]e|copying|notice|copyright", entry, re.I) and os.path.isfile(path):
            files.append(path)
    found = [read(path) for path in files]
    if not found:
        for start, file in MISSING.items():
            if name.startswith(start):
                return [read(os.path.join(ROOT, "scripts", "licenses", file))]
        sys.exit(f"{name} ({license}) has no license file; add one to scripts/licenses")
    if "MIT" in license and "AND" not in license:
        mit = [text for text in found if "Permission is hereby granted, free of charge" in text]
        return mit or found
    return found


def main():
    folders = {}
    for package in json.loads(cargo("metadata", "--format-version", "1"))["packages"]:
        folders[package["name"], package["version"]] = (
            package["license"],
            os.path.dirname(package["manifest_path"]),
        )
    rows, users, order = [], {}, []
    for name, version in shipped():
        license, folder = folders[name, version]
        rows.append(f"| `{name}` {version} | {license} |")
        for text in texts(name, license, folder):
            text = "\n".join(line.rstrip() for line in text.replace("\f", "").splitlines()).strip("\n")
            key = " ".join(text.split())
            if key not in users:
                users[key] = []
                order.append((key, text))
            users[key].append(f"{name} {version}")
    parts = ["## Rust crates\n\n| Crate | License |\n|---|---|\n" + "\n".join(rows) + "\n"]
    for key, text in order:
        parts.append(f"### {', '.join(users[key])}\n\n````text\n{text}\n````\n")

    path = os.path.join(ROOT, "THIRD_PARTY_NOTICES.md")
    head, marker, _ = read(path).partition(MARKER)
    if not marker:
        sys.exit("THIRD_PARTY_NOTICES.md has no marker line")
    with open(path, "w", encoding="utf-8", newline="\n") as file:
        file.write(head + marker + "\n" + "\n".join(parts))
    print(f"{len(rows)} crates, {len(order)} license texts")


main()
