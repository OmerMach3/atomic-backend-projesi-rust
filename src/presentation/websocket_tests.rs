use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use super::{router, RaceService, WebSocketState};
use crate::infrastructure::{BroadcastRoomPublisher, InMemoryRaceRepository};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn command(client: &mut Client, value: serde_json::Value) {
    client.send(Message::Text(value.to_string())).await.unwrap();
}

async fn message(client: &mut Client, expected: &str) -> serde_json::Value {
    timeout(Duration::from_secs(2), async {
        loop {
            let text = client.next().await.unwrap().unwrap().into_text().unwrap();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            if value["type"] == expected {
                return value;
            }
        }
    })
    .await
    .expect("Beklenen WebSocket mesajı gelmedi")
}

#[tokio::test]
async fn websocket_enforces_roles_and_transfers_host_on_disconnect() {
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(
        Arc::new(InMemoryRaceRepository::default()),
        publisher.clone(),
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router(WebSocketState { service, publisher }))
            .await
            .unwrap();
    });
    let url = format!("ws://{address}/ws/race/room");
    let (mut host, _) = connect_async(&url).await.unwrap();
    command(
        &mut host,
        serde_json::json!({"action":"join","playerName":"Ali"}),
    )
    .await;
    assert_eq!(message(&mut host, "ROOM_HOST").await["playerName"], "Ali");
    let (mut player, _) = connect_async(&url).await.unwrap();
    command(
        &mut player,
        serde_json::json!({"action":"join","playerName":"Ayse"}),
    )
    .await;
    assert_eq!(message(&mut player, "ROOM_HOST").await["playerName"], "Ali");
    command(&mut player, serde_json::json!({"action":"start-race"})).await;
    message(&mut player, "ERROR").await;
    command(&mut host, serde_json::json!({"action":"start-race"})).await;
    message(&mut player, "START").await;
    let (mut outsider, _) = connect_async(&url).await.unwrap();
    command(&mut outsider, serde_json::json!({"action":"brake"})).await;
    message(&mut outsider, "ERROR").await;
    command(
        &mut player,
        serde_json::json!({
            "action":"reaction","playerName":"Ali","reactionTime":1,"distanceMeters":1
        }),
    )
    .await;
    message(&mut player, "ERROR").await;
    let result = serde_json::json!({
        "action":"reaction","playerName":"Ali","reactionTime":1,"distanceMeters":1
    });
    command(&mut host, result.clone()).await;
    command(&mut host, result).await;
    message(&mut host, "ERROR").await;
    command(&mut player, serde_json::json!({"action":"brake"})).await;
    message(&mut player, "FINISH").await;
    host.close(None).await.unwrap();
    assert_eq!(
        message(&mut player, "ROOM_HOST").await["playerName"],
        "Ayse"
    );
    command(&mut player, serde_json::json!({"action":"start-race"})).await;
    message(&mut player, "START").await;
    server.abort();
}
