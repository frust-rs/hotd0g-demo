# Yapp: demo chat app (SIMULATION PROP, FICTIONAL DATA)

A normal-looking chat app for the hotd0g explainer video. It plays the victim app: the one whose
sandboxed database "leaks" in the demo. Built with [Frust](https://frust.dev) and its beUI design
system (`frust-beui`).

- **Fictional data only.** On first launch it seeds `yapp.db` from `../mock-data/fixture.json`:
  made-up contacts, messages, and a "Hermes" assistant chat full of fake personal details
  (Alex Example, 555-01xx phone, the 4242 test card, the placeholder SSN 123-45-6789, `hunter2!`).
- **No network.** Hermes replies are canned lines streamed locally by beUI's `MockChatDriver`.
  Friends "type" and reply with one canned line.
- **Where the data lives.** `frust-database` opens `<app data dir>/databases/yapp.db` (SQLite,
  WAL). Tables: `contacts`, `messages`, `hermes`, `profile`. On the iOS Simulator the file is
  under `xcrun simctl get_app_container booted com.it.f0x.yapp data`.

## Screens

| Screen | Built from |
| --- | --- |
| Chats | `grouped_list` / `list_row` / `section_header`, `animated_badge`, large title |
| A conversation | `message_scroller`, `message`, `message_marker`, `message_bubble` (Solid / Soft), `loading_states` (Dots) for "typing…", `prompt_input` |
| Hermes | `chat_conversation` over a `ChatModel` + `MockChatDriver`, the whole beUI agent surface |

Screens switch with Frust's `pattern_switcher` and `SharedAxis::X`; the system back press goes
back via `back_fallback`.

## Run

Frust comes from GitHub `main` (`frust-rs/frust`). Resolved revision in `Cargo.lock`:
`d137caee4f7c8076e07cf159d5635c170cd95249`. Run `cargo update -p frust-ui` to move to the
latest `main`.

```sh
# Desktop preview (a 390×844 phone-sized window)
cargo run
YAPP_SCREEN=hermes cargo run      # open on Hermes (or: sam, jordan, group)

# Tests (database seed + append, helpers)
cargo test

# iOS Simulator
frust build ios --simulator --debug
xcrun simctl boot "iPhone 18 Pro"            # if none is booted
xcrun simctl install booted build/ios/Build/Products/Debug-iphonesimulator/Runner.app
xcrun simctl launch booted com.it.f0x.yapp
# or build + install + launch + logs in one go:
frust run -d "iPhone 18 Pro"

# Physical iPhone (set a development team in ios/Runner.xcodeproj first)
frust run -d <device name or udid>
```

`YAPP_SCREEN` also works on the Simulator: `SIMCTL_CHILD_YAPP_SCREEN=hermes xcrun simctl launch booted com.it.f0x.yapp`.

To reset the demo data, delete the app (or `yapp.db`) and launch again.
