use tokio::sync::broadcast;

use crate::domain::models::{RaceMessage, ReactionRequest};

pub type ConnectionId = u64;
pub type RaceId = u64;

pub struct RoomInfo {
    pub players: Vec<String>,
    pub host: Option<String>,
}

pub struct ReactionAccepted {
    pub race_id: RaceId,
    pub all_finished: bool,
}

pub trait RaceRepository: Send + Sync {
    fn add_player(
        &self,
        room: &str,
        connection: ConnectionId,
        name: String,
    ) -> Result<RoomInfo, &'static str>;
    fn remove_player(&self, room: &str, connection: ConnectionId) -> Option<RoomInfo>;
    fn start_race(&self, room: &str, connection: ConnectionId) -> Result<RaceId, &'static str>;
    fn add_reaction(
        &self,
        room: &str,
        connection: ConnectionId,
        reaction: ReactionRequest,
    ) -> Result<ReactionAccepted, &'static str>;
    fn request_brake(&self, room: &str, connection: ConnectionId) -> Result<RaceId, &'static str>;
    fn request_finish(&self, room: &str, race_id: RaceId);
    fn take_finished_results(&self, room: &str, race_id: RaceId) -> Option<Vec<ReactionRequest>>;
}

pub trait RoomPublisher: Send + Sync {
    fn publish(&self, room_code: &str, message: &RaceMessage);
    fn subscribe(&self, room_code: &str) -> broadcast::Receiver<String>;
}
