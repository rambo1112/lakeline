mod room;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    routing::get,
    Router,
};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/ws/{room}/{name}", get(upgrade))
        .fallback_service(tower_http::services::ServeDir::new("client/dist").precompressed_gzip())
        .with_state(Arc::new(room::Lobby::default()));
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .expect("port in use");
    println!("listening on http://localhost:{port}");
    axum::serve(listener, app).await.unwrap();
}

async fn upgrade(
    ws: WebSocketUpgrade,
    Path((room, name)): Path<(String, String)>,
    State(lobby): State<Arc<room::Lobby>>,
) -> axum::response::Response {
    ws.on_upgrade(move |socket| client(socket, lobby, room, name))
}

async fn client(mut socket: WebSocket, lobby: Arc<room::Lobby>, room: String, name: String) {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(8);
    let Some((room, id)) = lobby.join(room, name.chars().take(12).collect(), tx) else {
        return;
    }; // full
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(msg) = serde_json::from_str(text.as_str()) {
                        room.lock().unwrap().handle(id, msg);
                    }
                }
                Some(Ok(_)) => {}
                _ => break,
            },
            out = rx.recv() => match out {
                Some(text) => if socket.send(Message::Text(text.into())).await.is_err() { break },
                None => break,
            },
        }
    }
    room.lock().unwrap().leave(id);
}
