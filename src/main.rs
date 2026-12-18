mod application;
mod domain;
mod infrastructure;
mod presentation;

use std::sync::Arc;

use application::race_service::RaceService;
use infrastructure::{BroadcastRoomPublisher, InMemoryRaceRepository};
use presentation::websocket::{router, WebSocketState};

#[tokio::main]
async fn main() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(repository, publisher.clone()));
    let app = router(WebSocketState { service, publisher });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080")
        .await
        .expect("8080 portuna bağlanılamadı");

    println!("Sunucu 8080 portunda çalışıyor...");
    axum::serve(listener, app)
        .await
        .expect("HTTP sunucusu durdu");
}
