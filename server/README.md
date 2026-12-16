# hotd0g-server (SIMULATION)

Localhost demo receiver for the video's dashboard shot. Stores posted drops in memory, streams them
to the dashboard over SSE, and serves the built dashboard. It only ever holds the fictional fixture
from `../mock-data`. Wire contract: `../README.md`.

## Run

```sh
# from sample-apps/: build the dashboard, then run the server (dashboard at http://127.0.0.1:8787/)
(cd dashboard && trunk build --release) && (cd server && cargo run --release)
```

- `cargo run --release -- --seed` starts with one drop already loaded (dashboard check without a client).
- `HOTD0G_ADDR=0.0.0.0:8787 cargo run --release` listens on the LAN, for a physical phone; build the
  client with `HOTD0G_SERVER=http://<mac-lan-ip>:8787`. The iOS simulator can use the default
  `127.0.0.1:8787`.
- `HOTD0G_DIST=/path/to/dist` serves a dashboard build from elsewhere (default `../dashboard/dist`).

## Between takes

```sh
scripts/send-test-drop.sh                          # post the fixture as one drop (how the drop arrives in this repo; `evil-calc` is not published)
curl -X DELETE http://127.0.0.1:8787/api/drops     # clear the store; then reload the dashboard
```

Each drop logs one line: `drop #N <time> | <device> <os> | from <app> | <n> messages, <n> hermes turns`.
