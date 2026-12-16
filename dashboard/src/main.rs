//! The Kennel: live dashboard for the hotd0g video's simulated demo.
//!
//! SIMULATION ONLY. It shows drops posted to the localhost demo server (the bundled fictional
//! fixture). Same-origin by default; `?server=http://host:8787` points it elsewhere (e.g. under
//! `trunk serve`).

use std::collections::BTreeMap;

use gloo_net::http::Request;
use hotd0g_mock::{Drop, Fixture};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{EventSource, MessageEvent};

/// Delay between revealed fields, in ms.
const STAGGER_MS: u32 = 150;

fn server_base() -> String {
    let search = window().location().search().unwrap_or_default();
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()
        .and_then(|p| p.get("server"))
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_default()
}

/// `?static=1` turns animations off (stills, layout checks).
fn static_mode() -> bool {
    let search = window().location().search().unwrap_or_default();
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()
        .and_then(|p| p.get("static"))
        .is_some()
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let base = server_base();
    let drops = RwSignal::new(Vec::<Drop>::new());
    let connected = RwSignal::new(false);

    // Existing drops (newest first from the server).
    {
        let base = base.clone();
        leptos::task::spawn_local(async move {
            if let Ok(resp) = Request::get(&format!("{base}/api/drops")).send().await {
                if let Ok(list) = resp.json::<Vec<Drop>>().await {
                    drops.update(|d| {
                        for item in list.into_iter().rev() {
                            if !d.iter().any(|x| x.id == item.id) {
                                d.push(item);
                            }
                        }
                    });
                }
            }
        });
    }

    // Live stream.
    if let Ok(es) = EventSource::new(&format!("{base}/api/stream")) {
        let on_open = Closure::<dyn FnMut()>::new(move || connected.set(true));
        let on_err = Closure::<dyn FnMut()>::new(move || connected.set(false));
        let on_drop = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
            if let Some(text) = ev.data().as_string() {
                if let Ok(item) = serde_json::from_str::<Drop>(&text) {
                    drops.update(|d| {
                        if !d.iter().any(|x| x.id == item.id) {
                            d.push(item);
                        }
                    });
                }
            }
        });
        es.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        es.set_onerror(Some(on_err.as_ref().unchecked_ref()));
        let _ = es.add_event_listener_with_callback("drop", on_drop.as_ref().unchecked_ref());
        on_open.forget();
        on_err.forget();
        on_drop.forget();
    }

    let latest = Memo::new(move |_| drops.with(|d| d.last().cloned()));
    let count = move || drops.with(|d| d.len());

    view! {
        <div class="screen" class:static=static_mode()>
            <header class="top">
                <div class="brand">
                    <DogGlyph />
                    <span class="title">"THE KENNEL"</span>
                </div>
                <div class="top-right">
                    <span class="pill" class:live=move || connected.get()>
                        <span class="dot"></span>
                        {move || if connected.get() { "LIVE" } else { "OFFLINE" }}
                    </span>
                    <span class="counter">
                        <span class="counter-num">{count}</span>
                        <span class="counter-label">{move || if count() == 1 { " drop" } else { " drops" }}</span>
                    </span>
                </div>
            </header>
            {move || match latest.get() {
                None => view! { <Idle /> }.into_any(),
                // Keyed by id: a new drop remounts the view and replays the reveal.
                Some(d) => view! { <DropView drop=d /> }.into_any(),
            }}
            <div class="sim-badge">"SIMULATION · fictional data"</div>
        </div>
    }
}

#[component]
fn Idle() -> impl IntoView {
    view! {
        <main class="idle">
            <DogGlyph />
            <p class="idle-line">"waiting for a good boy"<span class="dots"></span></p>
        </main>
    }
}

#[component]
fn DogGlyph() -> impl IntoView {
    // Original mark: a sausage in a bun with two ears and an eye. No third-party logo.
    view! {
        <svg class="glyph" viewBox="0 0 64 40" aria-hidden="true">
            <path d="M14 6 L20 0 L22 10 Z" fill="#ca3f04" />
            <path d="M24 6 L30 0 L31 10 Z" fill="#ca3f04" />
            <rect x="4" y="14" width="56" height="18" rx="9" fill="#2a1a12" />
            <rect x="8" y="8" width="48" height="14" rx="7" fill="#ca3f04" />
            <circle cx="16" cy="14" r="2" fill="#0b0b0d" />
            <path d="M14 18 q18 6 36 0" stroke="#f5d06b" stroke-width="2" fill="none" stroke-linecap="round" />
        </svg>
    }
}

/// One field row with a staggered reveal.
fn field(idx: u32, label: &'static str, value: String, hot: bool) -> impl IntoView {
    let delay = format!("animation-delay: {}ms", idx * STAGGER_MS);
    view! {
        <div class="field reveal" class:hot=hot style=delay>
            <span class="label">{label}</span>
            <span class="value">{value}</span>
        </div>
    }
}

#[component]
fn DropView(drop: Drop) -> impl IntoView {
    let Fixture { profile: p, contacts, messages, hermes, photos } = drop.drop.data.clone();
    let names: BTreeMap<String, String> =
        contacts.iter().map(|c| (c.id.clone(), format!("{} {}", c.avatar, c.name))).collect();

    let fields = vec![
        ("Name", p.name, false),
        ("Address", p.address, false),
        ("Phone", p.phone, false),
        ("Email", p.email, false),
        ("Date of birth", p.dob, false),
        ("SSN", p.ssn, true),
        ("Card", format!("{} {}", p.card.brand, p.card.number), true),
        ("Exp / CVC", format!("{} / {}", p.card.exp, p.card.cvc), true),
        ("Bank", p.bank.name, false),
        ("Login", format!("{} / {}", p.bank.username, p.bank.password), true),
    ];
    let n_fields = fields.len() as u32;
    let profile_rows = fields
        .into_iter()
        .enumerate()
        .map(|(i, (l, v, hot))| field(i as u32 + 1, l, v, hot))
        .collect_view();

    // Chats grouped by conversation, in fixture order of first appearance.
    let mut order: Vec<String> = Vec::new();
    let mut by_chat: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for m in &messages {
        if !order.contains(&m.chat) {
            order.push(m.chat.clone());
        }
        let who = if m.from == "me" { "me".to_string() } else { names.get(&m.from).cloned().unwrap_or(m.from.clone()) };
        by_chat.entry(m.chat.clone()).or_default().push((who, m.text.clone()));
    }
    let mut i = n_fields;
    let chats = order
        .into_iter()
        .map(|chat| {
            let title = names.get(&chat).cloned().unwrap_or(chat.clone());
            let lines = by_chat.remove(&chat).unwrap_or_default();
            i += 1;
            let delay = format!("animation-delay: {}ms", i * STAGGER_MS);
            view! {
                <div class="chat reveal" style=delay>
                    <div class="chat-title">{title}</div>
                    {lines.into_iter().map(|(who, text)| {
                        let me = who == "me";
                        view! { <div class="msg" class:me=me><span class="who">{who}</span>" "{text}</div> }
                    }).collect_view()}
                </div>
            }
        })
        .collect_view();

    let hermes_rows = hermes
        .into_iter()
        .enumerate()
        .map(|(k, t)| {
            let delay = format!("animation-delay: {}ms", (n_fields + 4 + k as u32) * STAGGER_MS);
            let user = t.role == "user";
            view! {
                <div class="turn reveal" class:user=user style=delay>
                    <span class="role">{if user { "user" } else { "hermes" }}</span>
                    <span class="text">{t.text}</span>
                </div>
            }
        })
        .collect_view();

    let received = drop.received_at.get(11..19).unwrap_or("").to_string();

    view! {
        <main class="drop" data-id=drop.id>
            <section class="banner reveal" style="animation-delay: 0ms">
                <div class="banner-line">
                    <span class="tag">"DROP #"{drop.id}</span>
                    <span class="meta">{drop.drop.device}" · "{drop.drop.os}</span>
                    <span class="meta">"from "<b>{drop.drop.source_app}</b></span>
                    <span class="meta">{received}" UTC"</span>
                    <PhotoCount target=photos />
                </div>
                <div class="path typewriter">{drop.drop.path}<span class="ok">"  READ ✓"</span></div>
            </section>
            <section class="grid">
                <div class="card profile">
                    <h2>"Profile"</h2>
                    {profile_rows}
                </div>
                <div class="card chats">
                    <h2>"Chats"</h2>
                    {chats}
                </div>
                <div class="card hermes">
                    <h2>"Hermes transcript"</h2>
                    {hermes_rows}
                </div>
            </section>
        </main>
    }
}

/// "📷 4,812 photos", counting up over ~1.5 s.
#[component]
fn PhotoCount(target: u32) -> impl IntoView {
    let shown = RwSignal::new(if static_mode() { target } else { 0u32 });
    let step = (target / 40).max(1);
    if static_mode() {
        // Already at target; no ticker.
    } else if let Ok(handle) = set_interval_with_handle(
        move || {
            shown.update(|v| *v = (*v + step).min(target));
        },
        std::time::Duration::from_millis(35),
    ) {
        on_cleanup(move || handle.clear());
    }
    view! { <span class="photos">"📷 "{move || fmt_thousands(shown.get())}" photos"</span> }
}

fn fmt_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
