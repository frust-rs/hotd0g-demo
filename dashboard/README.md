# The Kennel (hotd0g-dashboard, SIMULATION)

Leptos (CSR) dashboard for the video's exfiltration shot, designed for a 1920×1080 screen recording:
dark, one accent (Frust orange `#ca3f04`). Shows the newest drop from the demo server: a banner
(device, OS, source app, staged path with a typed-out `READ ✓`, a photo count that counts up), then
Profile, Chats and Hermes transcript panels whose rows reveal one by one, 150 ms apart. A corner
badge reads "SIMULATION · fictional data". Every value is the fictional fixture in `../mock-data`.

## Run

```sh
# from sample-apps/: build, then serve it through the demo server at http://127.0.0.1:8787/
(cd dashboard && trunk build --release) && (cd server && cargo run --release)
```

- Recording: open `http://127.0.0.1:8787/` in a 1920×1080 browser window (full screen, zoom 100%),
  wait for "waiting for a good boy…", then run `../server/scripts/send-test-drop.sh`.
  A new drop replaces the view and replays the reveal.
- `?static=1` shows everything with no animation (stills, layout checks).
- `?server=http://host:8787` points the page at another server (e.g. under `trunk serve`, which uses
  its own port).
- Reset between takes: `curl -X DELETE http://127.0.0.1:8787/api/drops`, then reload.
