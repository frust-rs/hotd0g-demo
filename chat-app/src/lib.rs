//! Yapp: a perfectly normal chat app, built with Frust and the beUI design system.
//!
//! A prop for the hotd0g explainer video. Every contact, message and "Hermes" turn is
//! fictional (`hotd0g_mock::fixture()`), seeded into this app's own SQLite database
//! (`yapp.db`, see [`store`]) on first launch. The app makes no network calls at all.
//!
//! Three screens, one root component:
//!
//! - **Chats**: the conversation list, with Hermes, the assistant, pinned on top.
//! - **A conversation**: bubbles over a composer. A friend "types" and answers with a
//!   canned line a moment after you send.
//! - **Hermes**: beUI's assembled agent conversation (`chat_conversation`) over a
//!   `ChatModel`, streaming canned replies. No model, no network.
//!
//! Screens swap under a horizontal shared-axis transition; the system back press (and the
//! back button) returns to the list.

pub mod clock;
pub mod screens;
pub mod store;

use std::sync::Arc;
use std::time::Duration;

use frust::motion::patterns::SharedAxis;
use frust::motion::switcher::pattern_switcher;
use frust::{
    AsyncValue, BackFallback, Brightness, Component, Get, GetUntracked, RwSignal, Set, TaskError,
    UseTask, View, back_fallback, column, safe_area, spawn_blocking, stack, use_task,
};
use frust_beui::Density;
use frust_beui::agents::chat_app::{ChatMessage, ChatModel, ChatRole, mock_chat_driver};

use crate::clock::FrameClock;
use crate::store::{HermesTurn, Message, Snapshot};

/// Which screen is showing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The conversation list.
    Chats,
    /// One friend's conversation, by contact id.
    Chat(String),
    /// The Hermes assistant.
    Hermes,
}

impl Screen {
    /// The key the screen transition switches on.
    fn key(&self) -> u64 {
        match self {
            Screen::Chats => 0,
            Screen::Hermes => 1,
            Screen::Chat(id) => 2 + id.bytes().fold(0u64, |h, b| h.wrapping_mul(31) + b as u64),
        }
    }
}

/// The canned replies Hermes cycles through. Cheerful, reassuring, and (in this video)
/// wrong about where your data ends up.
pub const HERMES_REPLIES: [&str; 4] = [
    "Got it! I've saved that securely on this device. \u{1f512}",
    "Totally safe with me. Nothing ever leaves this app's sandbox. \u{2728}",
    "Noted! Anything else you'd like me to remember for you?",
    "Done. Your secrets are my secrets. \u{1f91d}",
];

/// What a friend says back, by contact id. One line each, then they go quiet.
fn friend_reply(chat: &str) -> &'static str {
    match chat {
        "sam" => "ok but did you benchmark it",
        "jordan" => "fine. pineapple. but i'm bringing hot sauce",
        "group" => "\u{1f525}\u{1f525}\u{1f525}",
        _ => "\u{1f44d}",
    }
}

/// How long a friend waits before starting to type, and how long they type.
const FRIEND_WAIT: Duration = Duration::from_millis(900);
const FRIEND_TYPING: Duration = Duration::from_millis(1600);

/// Hermes' reveal rate (characters per second) and first-token wait.
const HERMES_RATE: f64 = 60.0;
const HERMES_FIRST_TOKEN: Duration = Duration::from_millis(700);

/// A friend's pending reply.
#[derive(Clone, Debug)]
pub struct Typing {
    pub chat: String,
    pub elapsed: Duration,
}

/// The whole app state.
pub struct AppState {
    /// The screen showing.
    pub screen: Screen,
    /// Whether the last screen change was "back" (the transition plays reversed).
    pub going_back: bool,
    /// Mirrors `screen != Chats` for the back fallback, which runs without the state.
    pub can_go_back: RwSignal<bool>,
    /// Set by the back fallback; consumed in `build`.
    pub back_requested: RwSignal<bool>,
    /// Claims the system back press while a conversation is open.
    pub back: BackFallback,
    /// The database load, run once off the UI thread.
    pub load: UseTask<Snapshot>,
    /// What the UI shows, once loaded.
    pub data: Option<Snapshot>,
    /// The friend-conversation composer's text.
    pub draft: String,
    /// A friend's reply in flight.
    pub typing: Option<Typing>,
    /// The Hermes conversation.
    pub hermes: ChatModel,
    /// How many Hermes turns are already in the database.
    pub hermes_saved: usize,
    /// Which canned Hermes reply comes next.
    pub hermes_next: usize,
    /// Drives Hermes streaming and the typing delay.
    pub clock: FrameClock,
}

/// The database load's error type (`use_task` wants an `Error`).
#[derive(Debug)]
pub struct LoadError(String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

impl AppState {
    fn new() -> Self {
        let can_go_back = RwSignal::new(false);
        let back_requested = RwSignal::new(false);
        Self {
            screen: Screen::Chats,
            going_back: false,
            can_go_back,
            back_requested,
            back: BackFallback::new(
                move || can_go_back.get_untracked(),
                move || back_requested.set(true),
            ),
            load: use_task(|| async {
                spawn_blocking(store::open_and_load)
                    .await
                    .map_err(|e| LoadError(e.to_string()))?
                    .map_err(|e| LoadError(e.to_string()))
            }),
            data: None,
            draft: String::new(),
            typing: None,
            hermes: ChatModel::new(),
            hermes_saved: 0,
            hermes_next: 0,
            clock: FrameClock::default(),
        }
    }

    /// Open `screen`.
    pub fn open(&mut self, screen: Screen) {
        self.going_back = false;
        self.draft.clear();
        self.can_go_back.set(screen != Screen::Chats);
        self.screen = screen;
    }

    /// Return to the conversation list.
    pub fn go_back(&mut self) {
        self.going_back = true;
        self.draft.clear();
        self.can_go_back.set(false);
        self.screen = Screen::Chats;
    }

    /// Adopt the loaded snapshot: the Hermes history becomes the model's transcript.
    ///
    /// `YAPP_SCREEN` (`hermes`, or a contact id such as `sam`) opens that screen first,
    /// for setting up a shot; unset, the app opens on the chat list.
    fn adopt(&mut self, snap: Snapshot) {
        if let Ok(start) = std::env::var("YAPP_SCREEN") {
            match start.as_str() {
                "hermes" => self.open(Screen::Hermes),
                id if snap.contacts.iter().any(|c| c.id == id) => {
                    self.open(Screen::Chat(id.to_string()));
                }
                _ => {}
            }
        }
        let history = snap
            .hermes
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let role = if t.role == "user" {
                    ChatRole::User
                } else {
                    ChatRole::Assistant
                };
                ChatMessage::new(format!("h{i}"), role, t.body.clone())
            })
            .collect();
        self.hermes_saved = snap.hermes.len();
        self.hermes = ChatModel::new()
            .with_driver(self.next_driver_reply())
            .with_history(history);
        self.data = Some(snap);
    }

    fn next_driver_reply(&mut self) -> frust_beui::agents::chat_app::MockChatDriver {
        let reply = HERMES_REPLIES[self.hermes_next % HERMES_REPLIES.len()];
        self.hermes_next += 1;
        mock_chat_driver(reply)
            .chars_per_second(HERMES_RATE)
            .first_token_delay(HERMES_FIRST_TOKEN)
    }

    /// Send the composer's text into the open friend conversation.
    pub fn send_to_friend(&mut self, chat: &str, text: String) {
        let body = text.trim().to_string();
        if body.is_empty() {
            return;
        }
        self.draft.clear();
        self.push_message(Message {
            chat: chat.to_string(),
            sender: "me".to_string(),
            body,
            ts: now_rfc3339(),
        });
        self.typing = Some(Typing {
            chat: chat.to_string(),
            elapsed: Duration::ZERO,
        });
    }

    /// Append `m` to the UI and, off the UI thread, to the database.
    fn push_message(&mut self, m: Message) {
        let Some(data) = self.data.as_mut() else {
            return;
        };
        data.messages.push(m.clone());
        let db = Arc::clone(&data.db);
        drop(spawn_blocking(move || {
            if let Err(e) = store::append_message(&db, &m) {
                log::warn!("yapp: could not save a message: {e}");
            }
        }));
    }

    /// Send `text` to Hermes.
    pub fn ask_hermes(&mut self, text: String) {
        if self.hermes.is_busy() {
            return;
        }
        let driver = self.next_driver_reply();
        self.hermes = std::mem::take(&mut self.hermes).with_driver(driver);
        self.hermes.submit(text);
    }

    /// Save any Hermes turns that have settled since the last save.
    fn save_settled_hermes(&mut self) {
        let Some(data) = self.data.as_ref() else {
            return;
        };
        let settled: Vec<HermesTurn> = self
            .hermes
            .messages()
            .iter()
            .skip(self.hermes_saved)
            .take_while(|m| !m.is_streaming() && !(self.hermes.is_busy() && m.role() == ChatRole::Assistant))
            .map(|m| HermesTurn {
                role: match m.role() {
                    ChatRole::User => "user".to_string(),
                    ChatRole::Assistant => "assistant".to_string(),
                },
                body: m.content().to_string(),
            })
            .collect();
        if settled.is_empty() {
            return;
        }
        self.hermes_saved += settled.len();
        let db = Arc::clone(&data.db);
        drop(spawn_blocking(move || {
            for turn in &settled {
                if let Err(e) = store::append_hermes(&db, turn) {
                    log::warn!("yapp: could not save a Hermes turn: {e}");
                }
            }
        }));
    }

    /// Step everything that moves with time by one frame.
    fn advance(&mut self, delta: Duration) {
        self.hermes.advance(delta);
        self.save_settled_hermes();

        if let Some(typing) = self.typing.as_mut() {
            typing.elapsed += delta;
            if typing.elapsed >= FRIEND_WAIT + FRIEND_TYPING {
                let chat = typing.chat.clone();
                self.typing = None;
                self.push_message(Message {
                    sender: chat.clone(),
                    body: friend_reply(&chat).to_string(),
                    chat,
                    ts: now_rfc3339(),
                });
            }
        }
    }

    /// Whether something still owes a frame.
    fn animating(&self) -> bool {
        self.hermes.is_busy() || self.typing.is_some()
    }

    /// Whether the friend in `chat` is visibly typing right now.
    pub fn friend_is_typing(&self, chat: &str) -> bool {
        self.typing
            .as_ref()
            .is_some_and(|t| t.chat == chat && t.elapsed >= FRIEND_WAIT)
    }
}

/// The current UTC time as RFC 3339, without pulling in a date crate.
fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// `HH:MM` from an RFC 3339 timestamp.
pub fn clock_time(ts: &str) -> String {
    ts.get(11..16).unwrap_or("").to_string()
}

#[derive(Default)]
struct YappApp;

impl Component for YappApp {
    type State = AppState;

    fn init(&self) -> AppState {
        AppState::new()
    }

    fn build(&self, state: &mut AppState) -> impl View<AppState> {
        if state.data.is_none() {
            if let AsyncValue::Ready(snap) = state.load.signal().get() {
                state.adopt(snap);
            } else if let AsyncValue::Error(e) = state.load.signal().get() {
                log::error!("yapp: could not open yapp.db: {}", TaskErrorText(&e));
            }
        }
        if state.back_requested.get() {
            state.back_requested.set(false);
            state.go_back();
        }

        let delta = state.clock.tick();
        state.advance(delta);

        let body = screens::body(state);
        let content = pattern_switcher::<AppState, SharedAxis, _>(
            state.screen.key(),
            SharedAxis::X,
            body,
        )
        .reverse(state.going_back);

        let app = stack()
            .child(safe_area(content).keyboard(true))
            .child(state.clock.pump(state.animating()));
        back_fallback(&state.back, column().flex(1, app))
    }
}

/// Formats a task error for the log.
struct TaskErrorText<'a>(&'a TaskError);

impl std::fmt::Display for TaskErrorText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

frust::app!(
    YappApp,
    setup = {
        // beUI, at the phone density, pinned dark for the recording.
        frust_beui::install_with_density(Density::Touch);
        frust::set_app_theme(
            frust_beui::theme_with_density(Density::Touch).with_brightness(Brightness::Dark),
        );
    },
    desktop = {
        frust::DesktopConfig::new()
            .with_app_name("Yapp")
            .with_app_id("com.it.f0x.yapp")
            .with_initial_size((390.0, 844.0))
    }
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_render_as_wall_clock_time() {
        assert_eq!(clock_time("2026-12-15T21:02:00Z"), "21:02");
        let now = now_rfc3339();
        assert_eq!(now.len(), 20);
        assert!(now.ends_with('Z'));
    }

    #[test]
    fn friends_have_a_reply() {
        for id in ["sam", "jordan", "group", "someone"] {
            assert!(!friend_reply(id).is_empty());
        }
    }
}
