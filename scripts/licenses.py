#!/usr/bin/env python3
"""Write THIRD-PARTY-LICENSES.txt for the macOS application. Run scripts/fetch.sh first."""
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

root = Path(__file__).resolve().parent.parent
ACCEPTED = {
    "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-3-Clause", "BSD-2-Clause", "0BSD", "ISC",
    "Zlib", "BSL-1.0", "CC0-1.0", "Unicode-3.0", "Unlicense", "MPL-2.0",
}
packages, used = {}, set()
for target in ("aarch64-apple-darwin", "x86_64-apple-darwin"):
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--filter-platform", target,
        "--manifest-path", str(root / "gpui/Cargo.toml"), "--config", str(root / "target/gpui-compat/config.toml"),
    ]))
    packages.update({p["id"]: p for p in meta["packages"]})
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    pending, seen = [meta["resolve"]["root"]], set()
    while pending:
        current = pending.pop()
        if current in seen:
            continue
        seen.add(current)
        pending += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    used |= seen

texts, missing, refused = defaultdict(list), [], []
for identifier in sorted(used, key=lambda i: (packages[i]["name"], packages[i]["version"])):
    package = packages[identifier]
    if package["name"] in ("rspad", "rspad-gpui"):
        continue
    label = f"{package['name']} {package['version']}"
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name))
    expression = (package["license"] or "").replace("/", " OR ").replace(" or ", " OR ")
    names = [n.strip(" ()") for n in re.split(r"\bOR\b|\bAND\b", expression) if n.strip(" ()")]
    if names and not any(n in ACCEPTED for n in names):
        refused.append(f"{label}: {expression}")
    if not files:
        missing.append(f"{label} ({expression or 'license not stated'}) {package['repository'] or ''}")
    for file in files:
        text = file.read_text("utf-8", "replace").strip().replace("\r\n", "\n")
        if text not in texts or label not in texts[text]:
            texts[text].append(label)
if refused:
    sys.exit("Licenses to review:\n" + "\n".join(refused))

rule = "\n\n" + "=" * 80 + "\n\n"
parts = [
    "Third-party licenses\n\nDNZ Notepad is based on NotepadRR, MIT, (c) 2026 Yunus Melih Gozutok. See LICENSE.\n"
    "The application also contains the packages below. Written by scripts/licenses.py."
]
if missing:
    parts.append("Packages without a license file in their source, with the license they state:\n\n" + "\n".join(missing))
parts += [", ".join(labels) + "\n\n" + text for text, labels in sorted(texts.items(), key=lambda item: item[1][0])]
(root / "THIRD-PARTY-LICENSES.txt").write_text(rule.join(parts) + "\n", "utf-8")
print(f"{len(used)} packages, {len(texts)} texts, {len(missing)} without a file")
