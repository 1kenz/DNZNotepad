#!/bin/bash
# Downloads the locked dependencies for an offline build. The build replaces some crates by
# patched copies, so a plain cargo fetch would rewrite gpui/Cargo.lock without them.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/gpui-compat
lock=$(mktemp)
cp gpui/Cargo.lock "$lock"
trap 'cp "$lock" gpui/Cargo.lock; rm -f "$lock"' EXIT
targets=(--target "$(rustc --print host-tuple)" --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin)
# The patch scripts need the original crates first.
cargo fetch --manifest-path gpui/Cargo.toml "${targets[@]}"
cp "$lock" gpui/Cargo.lock
python3 - <<'PY'
import os
from pathlib import Path
import runpy

stage = Path("target/gpui-compat")
os.environ["NRR_PATCH_CONFIG"] = "config.toml.new"
for script in ("gpui-compat", "gpui-highlighter", "gpui-syntect", "gpui-views"):
    runpy.run_path(f"scripts/{script}.py")
(stage / "config.toml.new").replace(stage / "config.toml")
PY
cargo fetch --locked --manifest-path gpui/Cargo.toml --config "$PWD/target/gpui-compat/config.toml" "${targets[@]}"
