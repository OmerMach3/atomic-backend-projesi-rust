use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use dashmap::DashMap;

use crate::{
    application::ports::{ConnectionId, RaceId, RaceRepository, RoomInfo, RoomPublisher},
    domain::models::{RaceMessage, ReactionPayload, ReactionRequest},
};

pub struct RaceService {
    repository: Arc<dyn RaceRepository>,
    publisher: Arc<dyn RoomPublisher>,
    next_connection: AtomicU64,
    room_locks: DashMap<String, ()>,
}

impl RaceService {
    pub fn new(repository: Arc<dyn RaceRepository>, publisher: Arc<dyn RoomPublisher>) -> Self {
        Self {
            repository,
            publisher,
            next_connection: AtomicU64::new(0),
            room_locks: DashMap::new(),
        }
    }

    pub fn new_connection(&self) -> ConnectionId {
        let mut current = self.next_connection.load(Ordering::Relaxed);
        loop {
            let next = current.checked_add(1).expect("Bağlantı kimliği tükendi");
            match self.next_connection.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return next,
                Err(actual) => current = actual,
            }
        }
    }

    pub fn join_room(
        &self,
        room: &str,
        connection: ConnectionId,
        name: String,
    ) -> Result<(), &'static str> {
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        let info = self.repository.add_player(room, connection, name)?;
        self.publish_room_info(room, info);
        Ok(())
    }

    pub fn leave_room(&self, room: &str, connection: ConnectionId) {
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        if let Some(info) = self.repository.remove_player(room, connection) {
            self.publish_room_info(room, info);
        }
    }

    fn publish_room_info(&self, room: &str, info: RoomInfo) {
        self.publisher.publish(
            room,
            &RaceMessage {
                msg_type: "LOBBY_UPDATE".to_string(),
                duration_ms: 0,
                players_or_results: Some(info.players),
                player_name: None,
                reaction_time: None,
                distance_meters: None,
            },
        );
        self.publisher.publish(
            room,
            &RaceMessage {
                msg_type: "ROOM_HOST".to_string(),
                duration_ms: 0,
                players_or_results: None,
                player_name: info.host,
                reaction_time: None,
                distance_meters: None,
            },
        );
    }

    pub fn start_race(
        self: &Arc<Self>,
        room: &str,
        connection: ConnectionId,
    ) -> Result<(), &'static str> {
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        let race_id = self.repository.start_race(room, connection)?;
        self.publisher.publish(
            room,
            &RaceMessage {
                msg_type: "START".to_string(),
                duration_ms: 5000,
                players_or_results: None,
                player_name: None,
                reaction_time: None,
                distance_meters: None,
            },
        );
        self.schedule_finish(room, race_id, Duration::from_secs(15));
        Ok(())
    }

    pub fn handle_reaction(
        self: &Arc<Self>,
        room: &str,
        connection: ConnectionId,
        payload: ReactionPayload,
    ) -> Result<(), &'static str> {
        let reaction = ReactionRequest {
            player_name: payload.player_name.ok_or("Oyuncu adı gerekli")?,
            reaction_ms: payload.reaction_time.ok_or("Tepki süresi gerekli")?,
            distance: payload.distance_meters.ok_or("Mesafe gerekli")?,
        };
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        let accepted = self.repository.add_reaction(room, connection, reaction)?;
        if accepted.all_finished {
            self.schedule_finish(room, accepted.race_id, Duration::from_secs(2));
        }
        self.try_send_finish(room, accepted.race_id);
        Ok(())
    }

    pub fn handle_brake(&self, room: &str, connection: ConnectionId) -> Result<(), &'static str> {
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        let race_id = self.repository.request_brake(room, connection)?;
        self.try_send_finish(room, race_id);
        Ok(())
    }

    fn schedule_finish(self: &Arc<Self>, room: &str, race_id: RaceId, delay: Duration) {
        let service = Arc::clone(self);
        let room = room.to_string();
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            service.request_finish(&room, race_id);
        });
    }

    fn request_finish(&self, room: &str, race_id: RaceId) {
        let _lock = self.room_locks.entry(room.to_string()).or_default();
        self.repository.request_finish(room, race_id);
        self.try_send_finish(room, race_id);
    }

    fn try_send_finish(&self, room: &str, race_id: RaceId) {
        let Some(results) = self.repository.take_finished_results(room, race_id) else {
            return;
        };
        self.publisher.publish(
            room,
            &RaceMessage {
                msg_type: "FINISH".to_string(),
                duration_ms: 0,
                players_or_results: Some(format_results(results)),
                player_name: None,
                reaction_time: None,
                distance_meters: None,
            },
        );
    }
}

fn format_results(mut reactions: Vec<ReactionRequest>) -> Vec<String> {
    reactions.sort_by_key(|reaction| reaction.reaction_ms.unsigned_abs());
    reactions
        .into_iter()
        .enumerate()
        .map(|(index, reaction)| {
            let status = if reaction.reaction_ms < 0 {
                "Erken"
            } else {
                "Geç"
            };
            format!(
                "{}. {}: {}ms ({}) - {:.1}m",
                index + 1,
                reaction.player_name,
                reaction.reaction_ms.unsigned_abs(),
                status,
                reaction.distance
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "race_service_tests.rs"]
mod tests;
