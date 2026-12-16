//! Yapp's three screens, each a pure function of [`AppState`].

use frust::{
    AnyView, Color, CrossAxisAlignment, EdgeInsets, Padding, SizedBox, View, any, column,
    container, row, scroll_view, text,
};
use frust_beui::BEUI_DARK;
use frust_beui::agents::chat_app::chat_conversation;
use frust_beui::agents::loading_states::{LoadingStatesVariant, loading_states};
use frust_beui::agents::message::{MessageFrom, message, message_marker};
use frust_beui::agents::message_bubble::{MessageBubbleAlign, MessageBubbleVariant, message_bubble};
use frust_beui::agents::message_scroller::message_scroller;
use frust_beui::agents::prompt_input::prompt_input;
use frust_beui::components::animated_badge::{AnimatedBadgeSize, AnimatedBadgeStatus, animated_badge};
use frust_beui::components::button::{ButtonSize, ButtonTone, button};
use frust_beui::components::grouped_list::{grouped_list, list_row, section_header};

use crate::{AppState, Screen, clock_time};

/// Horizontal page padding on a phone.
const PAGE_X: f64 = 16.0;

/// A round emoji face. Hermes gets beUI's accent gradient; everyone else a quiet disc.
fn face(emoji: String, edge: f64, hermes: bool) -> impl View<AppState> {
    let disc = container(text(emoji).size((edge * 0.5) as f32))
        .radius(edge / 2.0)
        .size_centered(edge, edge);
    if hermes {
        let g = BEUI_DARK.gradient_accent;
        disc.fill_brush(
            frust::peniko::Gradient::new_linear((0.0, 0.0), (edge, edge))
                .with_stops([g.from, g.to].as_slice()),
        )
    } else {
        disc.fill(Color::from_rgb8(0x2A, 0x2A, 0x2A))
            .border(BEUI_DARK.border_strong, 1.0)
    }
}

/// The showing screen's whole body.
pub fn body(state: &mut AppState) -> AnyView<AppState> {
    if state.data.is_none() {
        return any(loading());
    }
    match state.screen.clone() {
        Screen::Chats => any(chats(state)),
        Screen::Chat(id) => any(conversation(state, &id)),
        Screen::Hermes => any(hermes(state)),
    }
}

/// The first frames, while `yapp.db` opens.
fn loading() -> impl View<AppState> {
    column()
        .flex(1, SizedBox(None, None))
        .child(loading_states().variant(LoadingStatesVariant::Dots))
        .flex(1, SizedBox(None, None))
        .cross_axis(CrossAxisAlignment::Center)
}

// ---- Chats -----------------------------------------------------------------

/// The conversation list: a large title, Hermes pinned, then every friend.
fn chats(state: &AppState) -> impl View<AppState> {
    let data = state.data.as_ref().expect("loaded");

    let mut friends = Vec::new();
    let mut assistant = None;
    for contact in &data.contacts {
        let last = data.messages.iter().rev().find(|m| m.chat == contact.id);
        if contact.id == "hermes" {
            let preview = data
                .hermes
                .last()
                .map(|t| t.body.clone())
                .unwrap_or_else(|| "Ask me anything".to_string());
            assistant = Some(
                list_row::<AppState>("Hermes")
                    .leading(face(contact.avatar.clone(), 44.0, true))
                    .subtitle(preview)
                    .trailing(
                        animated_badge("AI")
                            .status(AnimatedBadgeStatus::Info)
                            .size(AnimatedBadgeSize::Sm),
                    )
                    .chevron(true)
                    .on_press(|s: &mut AppState| s.open(Screen::Hermes)),
            );
            continue;
        }
        let id = contact.id.clone();
        let mut row = list_row::<AppState>(contact.name.clone())
            .leading(face(contact.avatar.clone(), 44.0, false))
            .chevron(true)
            .on_press(move |s: &mut AppState| s.open(Screen::Chat(id.clone())));
        if let Some(last) = last {
            let who = if last.sender == "me" { "You: " } else { "" };
            row = row
                .subtitle(format!("{who}{}", last.body))
                .value(clock_time(&last.ts));
        }
        friends.push(row);
    }

    let list = column()
        .child(text("Chats").size(34.0))
        .child(SizedBox(None, Some(4.0)))
        .child(text(format!("{} conversations", data.contacts.len())).size(13.0))
        .child(SizedBox(None, Some(20.0)))
        .child(section_header("Assistant"))
        .child(SizedBox(None, Some(6.0)))
        .child(grouped_list(assistant.into_iter().collect::<Vec<_>>()))
        .child(SizedBox(None, Some(20.0)))
        .child(section_header("Messages"))
        .child(SizedBox(None, Some(6.0)))
        .child(grouped_list(friends))
        .cross_axis(CrossAxisAlignment::Stretch);

    scroll_view(Padding(
        EdgeInsets {
            left: PAGE_X,
            top: 12.0,
            right: PAGE_X,
            bottom: 24.0,
        },
        list,
    ))
}

// ---- Shared top bar --------------------------------------------------------

/// A conversation's top bar: back, avatar, name and a status line.
fn top_bar(emoji: String, name: String, status: String, hermes: bool) -> impl View<AppState> {
    let bar = row()
        .child(
            button("\u{2039} Chats", |s: &mut AppState| s.go_back())
                .tone(ButtonTone::Ghost)
                .size(ButtonSize::Sm),
        )
        .child(SizedBox(Some(4.0), None))
        .child(face(emoji, 36.0, hermes))
        .child(SizedBox(Some(10.0), None))
        .flex(
            1,
            column()
                .child(text(name).size(16.0))
                .child(text(status).size(12.0).color(BEUI_DARK.muted_foreground))
                .cross_axis(CrossAxisAlignment::Start),
        )
        .cross_axis(CrossAxisAlignment::Center);
    Padding(
        EdgeInsets {
            left: 8.0,
            top: 6.0,
            right: PAGE_X,
            bottom: 8.0,
        },
        bar,
    )
}

// ---- A friend's conversation -----------------------------------------------

/// One friend's conversation: bubbles over a composer.
fn conversation(state: &AppState, id: &str) -> impl View<AppState> {
    let data = state.data.as_ref().expect("loaded");
    let contact = data.contacts.iter().find(|c| c.id == id);
    let name = contact.map(|c| c.name.clone()).unwrap_or_default();
    let emoji = contact.map(|c| c.avatar.clone()).unwrap_or_default();
    let typing = state.friend_is_typing(id);

    let mut rows: Vec<AnyView<AppState>> = Vec::new();
    let thread: Vec<_> = data.messages.iter().filter(|m| m.chat == id).collect();
    if let Some(first) = thread.first() {
        rows.push(any(message_marker(format!("Today {}", clock_time(&first.ts)))));
    }
    let mut previous_sender: Option<&str> = None;
    for m in &thread {
        let mine = m.sender == "me";
        // Sent messages are solid (light) with dark ink; received ones soft.
        let (from, variant, align, ink) = if mine {
            (
                MessageFrom::User,
                MessageBubbleVariant::Solid,
                MessageBubbleAlign::End,
                BEUI_DARK.primary_foreground,
            )
        } else {
            (
                MessageFrom::Assistant,
                MessageBubbleVariant::Soft,
                MessageBubbleAlign::Start,
                BEUI_DARK.foreground,
            )
        };
        let mut row = message::<AppState, _>(
            from,
            message_bubble(text(m.body.clone()).size(15.0).color(ink))
                .variant(variant)
                .align(align)
                .animate_in(true),
        );
        // In the group chat, say who said it, once per run.
        if id == "group" && !mine && previous_sender != Some(m.sender.as_str()) {
            let sender = data
                .contacts
                .iter()
                .find(|c| c.id == m.sender)
                .map(|c| c.name.clone())
                .unwrap_or_default();
            row = row.name(sender);
        }
        previous_sender = Some(m.sender.as_str());
        rows.push(any(row));
    }
    if typing {
        rows.push(any(message::<AppState, _>(
            MessageFrom::Assistant,
            message_bubble(loading_states().variant(LoadingStatesVariant::Dots))
                .variant(MessageBubbleVariant::Soft)
                .align(MessageBubbleAlign::Start)
                .animate_in(true),
        )));
    }

    let status = if typing {
        "typing\u{2026}".to_string()
    } else {
        "online".to_string()
    };
    let chat_id = id.to_string();
    let composer = prompt_input::<AppState, _>(state.draft.clone(), |s, text| s.draft = text)
        .placeholder(format!("Message {name}"))
        .min_rows(1)
        .max_rows(4)
        .on_submit(move |s: &mut AppState, text| s.send_to_friend(&chat_id, text));

    column()
        .child(top_bar(emoji, name, status, false))
        .flex(
            1,
            Padding(
                EdgeInsets {
                    left: 12.0,
                    top: 0.0,
                    right: 12.0,
                    bottom: 0.0,
                },
                message_scroller(rows),
            ),
        )
        .child(Padding(EdgeInsets::all(12.0), composer))
        .cross_axis(CrossAxisAlignment::Stretch)
}

// ---- Hermes ----------------------------------------------------------------

/// The Hermes assistant: beUI's assembled agent conversation over the app's
/// `ChatModel`.
fn hermes(state: &AppState) -> impl View<AppState> {
    let status = if state.hermes.is_pending() {
        "thinking\u{2026}"
    } else if state.hermes.is_busy() {
        "typing\u{2026}"
    } else {
        "your personal AI assistant"
    };
    let emoji = state
        .data
        .as_ref()
        .and_then(|d| d.contacts.iter().find(|c| c.id == "hermes"))
        .map(|c| c.avatar.clone())
        .unwrap_or_else(|| "H".to_string());

    let conversation = chat_conversation::<AppState>(&state.hermes)
        .placeholder("Ask Hermes anything\u{2026}")
        .avatars("AE", emoji.clone())
        .on_input(|s: &mut AppState, value: String| s.hermes.set_input(value))
        .on_submit(|s: &mut AppState, value: String| s.ask_hermes(value))
        .on_stop(|s: &mut AppState| {
            s.hermes.stop();
        });

    column()
        .child(top_bar(emoji, "Hermes".to_string(), status.to_string(), true))
        .flex(1, conversation)
        .cross_axis(CrossAxisAlignment::Stretch)
}
