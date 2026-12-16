//! hotd0g-server: localhost demo receiver for the video's dashboard shot.
//!
//! SIMULATION ONLY. It stores, in memory, whatever `DropIn` JSON is posted to it (in practice the
//! bundled fictional fixture from `hotd0g-mock`) and streams it to the dashboard. See ../README.md.

use std::{
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
    routing::get,
};
use futures::Stream;
use hotd0g_mock::{Drop, DropIn, STAGED_PATH, fixture};
use tokio::sync::broadcast;
use tokio_stream::{StreamExt, wrappers::BroadcastStream};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

#[derive(Clone)]
struct AppState {
    drops: Arc<Mutex<Vec<Drop>>>,
    next_id: Arc<Mutex<u64>>,
    tx: broadcast::Sender<Drop>,
}

impl AppState {
    fn insert(&self, drop: DropIn) -> Drop {
        let id = {
            let mut n = self.next_id.lock().unwrap();
            *n += 1;
            *n
        };
        let stored = Drop {
            id,
            received_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            drop,
        };
        println!(
            "drop #{} {} | {} {} | from {} | {} messages, {} hermes turns",
            stored.id,
            stored.received_at,
            stored.drop.device,
            stored.drop.os,
            stored.drop.source_app,
            stored.drop.data.messages.len(),
            stored.drop.data.hermes.len()
        );
        self.drops.lock().unwrap().push(stored.clone());
        // No subscribers is fine.
        let _ = self.tx.send(stored.clone());
        stored
    }
}

async fn post_drop(State(st): State<AppState>, Json(body): Json<DropIn>) -> (StatusCode, Json<Drop>) {
    (StatusCode::CREATED, Json(st.insert(body)))
}

async fn list_drops(State(st): State<AppState>) -> Json<Vec<Drop>> {
    let mut v = st.drops.lock().unwrap().clone();
    v.reverse();
    Json(v)
}

async fn clear_drops(State(st): State<AppState>) -> StatusCode {
    st.drops.lock().unwrap().clear();
    println!("store cleared");
    StatusCode::NO_CONTENT
}

async fn stream(State(st): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = BroadcastStream::new(st.tx.subscribe());
    let events = rx.filter_map(|msg| {
        let drop = msg.ok()?;
        let json = serde_json::to_string(&drop).ok()?;
        Some(Ok(Event::default().event("drop").data(json)))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

fn seed_drop() -> DropIn {
    DropIn {
        device: "iPhone 13 mini".into(),
        os: "iOS 27.2".into(),
        source_app: "Yapp".into(),
        path: STAGED_PATH.into(),
        data: fixture(),
    }
}

#[tokio::main]
async fn main() {
    let seed = std::env::args().any(|a| a == "--seed");
    let addr: SocketAddr = std::env::var("HOTD0G_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()
        .expect("HOTD0G_ADDR must be host:port, e.g. 0.0.0.0:8787");

    let (tx, _) = broadcast::channel(64);
    let st = AppState { drops: Arc::default(), next_id: Arc::default(), tx };
    if seed {
        st.insert(seed_drop());
    }

    let dist: PathBuf = std::env::var("HOTD0G_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dashboard/dist"));
    if !dist.join("index.html").exists() {
        eprintln!("warning: {} has no index.html; build the dashboard with `trunk build --release` in ../dashboard", dist.display());
    }
    let static_files = ServeDir::new(&dist).fallback(ServeFile::new(dist.join("index.html")));

    let app = Router::new()
        .route("/api/drops", get(list_drops).post(post_drop).delete(clear_drops))
        .route("/api/stream", get(stream))
        .fallback_service(static_files)
        .layer(CorsLayer::very_permissive())
        .with_state(st);

    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind HOTD0G_ADDR");
    println!("hotd0g-server (SIMULATION, fictional data) listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .unwrap();
}
