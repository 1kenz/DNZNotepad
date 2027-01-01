#!/bin/bash
# Checks the HTML preview with real pages. Opens a window for a few seconds. macOS only.
set -euo pipefail
cd "$(dirname "$0")/.."
stage=$(mktemp -d)
server=
trap '[ -z "$server" ] || kill "$server" 2>/dev/null; rm -rf "$stage"' EXIT
mkdir -p "$stage/site/pages" "$stage/site/.hidden"
cp mac/MenuBarIcon.png "$stage/site/logo.png"
cp mac/MenuBarIcon.png "$stage/site/.hidden/logo.png"
cp mac/MenuBarIcon.png "$stage/outside.png"
ln -s ../outside.png "$stage/site/link.png"
echo '#h{color:rgb(255,0,0)}' > "$stage/site/style.css"
echo '{"ok":true}' > "$stage/site/data.json"
echo '{"secret":true}' > "$stage/site/.env.json"
echo '<p>old' > "$stage/site/pages/index.html"
# Every request that leaves the preview ends up in this file.
python3 - "$stage/port" "$stage/hits" <<'PY' &
import socket, sys
listener = socket.create_server(("127.0.0.1", 0))
open(sys.argv[1], "w").write(str(listener.getsockname()[1]))
while True:
    connection, _ = listener.accept()
    open(sys.argv[2], "a").write("hit\n")
    connection.close()
PY
server=$!
for _ in $(seq 50); do [ -s "$stage/port" ] && break; sleep 0.1; done
clang -fobjc-arc -fblocks -Wall mac/HtmlPreviewTests.m -framework AppKit -framework WebKit -o "$stage/test"
"$stage/test" "$(cd "$stage/site" && pwd -P)" "http://127.0.0.1:$(cat "$stage/port")"
if [ -e "$stage/hits" ]; then echo "FAIL the preview used the network"; exit 1; fi
echo "ok   no request left the preview"
