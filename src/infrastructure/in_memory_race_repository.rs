use std::collections::HashMap;

use dashmap::DashMap;

use crate::{
    application::ports::{ConnectionId, RaceId, RaceRepository, ReactionAccepted, RoomInfo},
    domain::models::ReactionRequest,
};

#[derive(Default)]
pub struct InMemoryRaceRepository {
    rooms: DashMap<String, Room>,
}

#[derive(Default)]
struct Room {
    players: Vec<(ConnectionId, String)>,
    next_race_id: RaceId,
    race: Option<Race>,
}

struct Race {
    id: RaceId,
    participants: HashMap<ConnectionId, String>,
    results: Vec<(ConnectionId, ReactionRequest)>,
    finish_requested: bool,
}

impl Room {
    fn info(&self) -> RoomInfo {
        RoomInfo {
            players: self.players.iter().map(|(_, name)| name.clone()).collect(),
            host: self.players.first().map(|(_, name)| name.clone()),
        }
    }
}

impl RaceRepository for InMemoryRaceRepository {
    fn add_player(
        &self,
        room: &str,
        connection: ConnectionId,
        name: String,
    ) -> Result<RoomInfo, &'static str> {
        if name.trim().is_empty() {
            return Err("Oyuncu adı boş olamaz");
        }

        let mut room = self.rooms.entry(room.to_string()).or_default();
        if room.players.iter().any(|(id, _)| *id == connection) {
            return Err("Bu bağlantı zaten odaya katılmış");
        }
        if room.players.iter().any(|(_, existing)| existing == &name) {
            return Err("Bu oyuncu adı odada kullanılıyor");
        }
        room.players.push((connection, name));
        Ok(room.info())
    }

    fn remove_player(&self, room: &str, connection: ConnectionId) -> Option<RoomInfo> {
        let mut room = self.rooms.get_mut(room)?;
        let index = room.players.iter().position(|(id, _)| *id == connection)?;
        room.players.remove(index);
        if room.players.is_empty() {
            room.race = None;
        }
        Some(room.info())
    }

    fn start_race(&self, room: &str, connection: ConnectionId) -> Result<RaceId, &'static str> {
        let mut room = self.rooms.get_mut(room).ok_or("Oda bulunamadı")?;
        if room.players.first().map(|(id, _)| *id) != Some(connection) {
            return Err("Yarışı yalnızca oda sahibi başlatabilir");
        }
        if room.race.is_some() {
            return Err("Odada zaten devam eden bir yarış var");
        }
        let id = room
            .next_race_id
            .checked_add(1)
            .ok_or("Yarış kimliği tükendi")?;
        room.next_race_id = id;
        room.race = Some(Race {
            id,
            participants: room.players.iter().cloned().collect(),
            results: Vec::new(),
            finish_requested: false,
        });
        Ok(id)
    }

    fn add_reaction(
        &self,
        room: &str,
        connection: ConnectionId,
        reaction: ReactionRequest,
    ) -> Result<ReactionAccepted, &'static str> {
        let mut room = self.rooms.get_mut(room).ok_or("Oda bulunamadı")?;
        if !room.players.iter().any(|(id, _)| *id == connection) {
            return Err("Oyuncu odaya katılmadı");
        }
        let race = room.race.as_mut().ok_or("Devam eden yarış yok")?;
        if race.participants.get(&connection) != Some(&reaction.player_name) {
            return Err("Oyuncu yarışa katılmadı veya oyuncu adı eşleşmiyor");
        }
        if race.results.iter().any(|(id, _)| *id == connection) {
            return Err("Oyuncu bu yarış için zaten sonuç gönderdi");
        }
        race.results.push((connection, reaction));
        Ok(ReactionAccepted {
            race_id: race.id,
            all_finished: race.results.len() == race.participants.len(),
        })
    }

    fn request_brake(&self, room: &str, connection: ConnectionId) -> Result<RaceId, &'static str> {
        let mut room = self.rooms.get_mut(room).ok_or("Oda bulunamadı")?;
        if !room.players.iter().any(|(id, _)| *id == connection) {
            return Err("Fren için odaya katılmalısınız");
        }
        let race = room.race.as_mut().ok_or("Devam eden yarış yok")?;
        race.finish_requested = true;
        Ok(race.id)
    }

    fn request_finish(&self, room: &str, race_id: RaceId) {
        if let Some(mut room) = self.rooms.get_mut(room) {
            if let Some(race) = room.race.as_mut().filter(|race| race.id == race_id) {
                race.finish_requested = true;
            }
        }
    }

    fn take_finished_results(&self, room: &str, race_id: RaceId) -> Option<Vec<ReactionRequest>> {
        let mut room = self.rooms.get_mut(room)?;
        let race = room.race.as_ref()?;
        if race.id != race_id || !race.finish_requested || race.results.is_empty() {
            return None;
        }
        let race = room.race.take()?;
        Some(race.results.into_iter().map(|(_, result)| result).collect())
    }
}

#[cfg(test)]
#[path = "in_memory_race_repository_tests.rs"]
mod tests;
