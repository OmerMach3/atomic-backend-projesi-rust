use std::sync::Arc;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;

use crate::{
    application::{ports::RoomPublisher, race_service::RaceService},
    domain::models::IncomingCommand,
};

#[derive(Clone)]
pub struct WebSocketState {
    pub service: Arc<RaceService>,
    pub publisher: Arc<dyn RoomPublisher>,
}

pub fn router(state: WebSocketState) -> Router {
    Router::new()
        .route("/ws/race/:room_code", get(ws_handler))
        .with_state(state)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(room_code): Path<String>,
    State(state): State<WebSocketState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, room_code, state))
}

async fn handle_socket(socket: WebSocket, room_code: String, state: WebSocketState) {
    let (mut sender, mut receiver) = socket.split();
    let mut room_messages = state.publisher.subscribe(&room_code);
    let (errors_tx, mut errors_rx) = mpsc::channel::<String>(32);
    let connection = state.service.new_connection();

    let mut send_task = tokio::spawn(async move {
        loop {
            let message = tokio::select! {
                message = room_messages.recv() => match message {
                    Ok(message) => message,
                    Err(error) => {
                        eprintln!("Oda mesajı alınamadı: {error}");
                        break;
                    }
                },
                error = errors_rx.recv() => match error {
                    Some(error) => error,
                    None => break,
                },
            };
            if sender.send(Message::Text(message)).await.is_err() {
                break;
            }
        }
    });

    let service = Arc::clone(&state.service);
    let incoming_room_code = room_code.clone();
    let mut receive_task = tokio::spawn(async move {
        while let Some(Ok(Message::Text(text))) = receiver.next().await {
            let result = match serde_json::from_str::<IncomingCommand>(&text) {
                Ok(IncomingCommand::Join { player_name }) => {
                    service.join_room(&incoming_room_code, connection, player_name)
                }
                Ok(IncomingCommand::StartRace) => {
                    service.start_race(&incoming_room_code, connection)
                }
                Ok(IncomingCommand::Reaction { message }) => {
                    service.handle_reaction(&incoming_room_code, connection, message)
                }
                Ok(IncomingCommand::Brake) => service.handle_brake(&incoming_room_code, connection),
                Err(error) => {
                    eprintln!("Geçersiz mesaj formatı: {error}");
                    Err("Geçersiz mesaj formatı")
                }
            };
            if let Err(error) = result {
                eprintln!("Oda komutu reddedildi: {error}");
                let message = serde_json::json!({ "type": "ERROR", "message": error }).to_string();
                if errors_tx.try_send(message).is_err() {
                    eprintln!("Hata mesajı bağlantıya iletilemedi");
                    break;
                }
            }
        }
    });

    tokio::select! {
        _ = (&mut send_task) => {
            receive_task.abort();
            let _ = receive_task.await;
        },
        _ = (&mut receive_task) => {
            send_task.abort();
            let _ = send_task.await;
        },
    }
    state.service.leave_room(&room_code, connection);
}

#[cfg(test)]
#[path = "websocket_tests.rs"]
mod tests;
