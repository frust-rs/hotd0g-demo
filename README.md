# hotd0g-demo

The demo apps from our video about **hotd0g**, a publicly disclosed iOS sandbox escape. Everything here
is a **re-enactment with fictional data**. Nothing in this repository exploits anything.

▶ **Watch the video:** [PSA: This app stole my database — an iPhone 0-day exploit](https://youtu.be/AoTa4HQo0CY)

## We kept the exploit out of this repo

The video shows a calculator app, `evil-calc`, quietly reading a chat app's data and sending it to a
server. That app is **not in this repository**, on purpose. We are not publishing anything that
attacks a phone, and we don't link to or reproduce the public proof of concept.

What's here is everything around it: the victim app, the receiving server, and the dashboard. None of
it touches another app's files. The "stolen" data is a bundled, fictional fixture
(`mock-data/fixture.json`) that never leaves your machine unless you send it yourself.

- No code here calls `siriactionsd`, builds or resolves bookmarks, uses XPC, or uses a file provider.
- Every name, address, card number, SSN, login and message is fictional: Alex Example, 555-01xx phone
  numbers, `example.com` addresses, Stripe's 4242 test card, the placeholder SSN 123-45-6789, and the
  password `hunter2!`.
- The server is a localhost demo receiver for the dashboard shot, not infrastructure.

If you want to protect yourself from the real bug: install apps only from sources you trust, update iOS
as soon as a fix ships, and don't install apps that claim to check whether you're vulnerable.

## What's inside

| Path | What | Stack |
| --- | --- | --- |
| `chat-app/` | **Yapp**: a normal chat app with a "Hermes" assistant, history in SQLite | Rust, [Frust](https://frust.dev) + `frust-beui` |
| `server/` | demo receiver: stores drops in memory, streams them to the dashboard, serves it | Rust, axum, tokio |
| `dashboard/` | **The Kennel**: a live view of received drops | Rust, Leptos (CSR, trunk) |
| `mock-data/` | the shared fictional dataset and wire types (`hotd0g-mock` crate) | Rust, serde |

The Frust apps build against Frust's `main` branch on GitHub (`frust-rs/frust`), with the
`frust-beui` plugin for the design.

## Run it

```sh
# the dashboard and the server (open http://127.0.0.1:8787/)
(cd dashboard && trunk build --release) && (cd server && cargo run --release)

# send the fictional fixture as one drop, the way it arrives in the video
server/scripts/send-test-drop.sh

# clear the dashboard between takes
curl -X DELETE http://127.0.0.1:8787/api/drops

# Yapp on a simulator or device (see `frust devices`)
cd chat-app && frust run -d <device>
```

## Wire contract (server)

Default address `http://127.0.0.1:8787` (override with `HOTD0G_ADDR`).

- `POST /api/drops`: body `hotd0g_mock::DropIn` (JSON). Returns `hotd0g_mock::Drop` (adds `id` and `received_at`).
- `GET /api/drops`: `Vec<hotd0g_mock::Drop>`, newest first.
- `DELETE /api/drops`: clears the store.
- `GET /api/stream`: Server-Sent Events, event name `drop`, data is one `Drop` as JSON.
- `GET /`: the built dashboard (`dashboard/dist`).
