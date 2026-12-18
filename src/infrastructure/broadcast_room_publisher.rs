use dashmap::DashMap;
use tokio::sync::broadcast;

use crate::{application::ports::RoomPublisher, domain::models::RaceMessage};

#[derive(Default)]
pub struct BroadcastRoomPublisher {
    room_channels: DashMap<String, broadcast::Sender<String>>,
}

impl BroadcastRoomPublisher {
    fn get_or_create_channel(&self, room_code: &str) -> broadcast::Sender<String> {
        self.room_channels
            .entry(room_code.to_string())
            .or_insert_with(|| {
                let (sender, _) = broadcast::channel(100);
                sender
            })
            .clone()
    }
}

impl RoomPublisher for BroadcastRoomPublisher {
    fn publish(&self, room_code: &str, message: &RaceMessage) {
        match serde_json::to_string(message) {
            Ok(json) => {
                let _ = self.get_or_create_channel(room_code).send(json);
            }
            Err(error) => {
                eprintln!("Oda mesajı JSON'a dönüştürülemedi: {error}");
            }
        }
    }

    fn subscribe(&self, room_code: &str) -> broadcast::Receiver<String> {
        self.get_or_create_channel(room_code).subscribe()
    }
}
