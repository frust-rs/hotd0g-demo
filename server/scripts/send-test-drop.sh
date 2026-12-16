#!/usr/bin/env bash
# Post the bundled fictional fixture to the demo server as one DropIn (stand-in for the calculator).
# Usage: scripts/send-test-drop.sh [server-url]   (default http://127.0.0.1:8787)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
server="${1:-${HOTD0G_SERVER:-http://127.0.0.1:8787}}"
fixture="$here/../../mock-data/fixture.json"
body="$(printf '{"device":"iPhone 13 mini","os":"iOS 27.2","source_app":"Yapp","path":"/private/var/mobile/Containers/Data/Application/7A3F…/Library/yapp.db","data":%s}' "$(cat "$fixture")")"
curl -sS -X POST -H 'content-type: application/json' --data-binary "$body" "$server/api/drops"
echo
