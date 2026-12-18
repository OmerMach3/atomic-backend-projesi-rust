use std::{sync::Arc, time::Duration};

use super::{format_results, RaceService};
use crate::{
    application::ports::RoomPublisher,
    domain::models::{ReactionPayload, ReactionRequest},
    infrastructure::{BroadcastRoomPublisher, InMemoryRaceRepository},
};

fn reaction(name: &str) -> ReactionPayload {
    ReactionPayload {
        player_name: Some(name.to_string()),
        reaction_time: Some(5),
        distance_meters: Some(1.0),
    }
}

#[tokio::test]
async fn enforces_connection_authorization_and_result_ownership() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(repository, publisher.clone()));
    let mut messages = publisher.subscribe("room");
    let host = service.new_connection();
    let player = service.new_connection();
    let outsider = service.new_connection();

    assert!(service
        .handle_reaction("empty", outsider, reaction("Ali"))
        .is_err());
    assert!(service.start_race("empty", outsider).is_err());
    service.join_room("room", host, "Ali".into()).unwrap();
    service.join_room("room", player, "Ayşe".into()).unwrap();
    assert!(service.join_room("room", outsider, "Ali".into()).is_err());
    assert!(service.start_race("room", player).is_err());
    assert!(service.handle_brake("room", outsider).is_err());
    service.start_race("room", host).unwrap();
    assert!(service.start_race("room", host).is_err());
    service.join_room("room", outsider, "Can".into()).unwrap();
    assert!(service
        .handle_reaction("room", outsider, reaction("Can"))
        .is_err());
    assert!(service
        .handle_reaction("room", player, reaction("Ali"))
        .is_err());
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    assert!(service
        .handle_reaction("room", host, reaction("Ali"))
        .is_err());
    service.handle_brake("room", player).unwrap();

    let types: Vec<String> = std::iter::from_fn(|| messages.try_recv().ok())
        .map(|message| {
            serde_json::from_str::<serde_json::Value>(&message).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        types,
        [
            "LOBBY_UPDATE",
            "ROOM_HOST",
            "LOBBY_UPDATE",
            "ROOM_HOST",
            "START",
            "LOBBY_UPDATE",
            "ROOM_HOST",
            "FINISH"
        ]
    );
    service.leave_room("room", host);
    assert!(service.start_race("room", host).is_err());
    assert!(service.start_race("room", player).is_ok());
}

#[tokio::test]
async fn old_timer_cannot_finish_a_new_race_and_empty_finish_waits() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(repository.clone(), publisher.clone()));
    let mut messages = publisher.subscribe("room");
    let host = service.new_connection();
    service.join_room("room", host, "Ali".into()).unwrap();
    service.start_race("room", host).unwrap();
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    service.handle_brake("room", host).unwrap();
    service.start_race("room", host).unwrap();

    // Simulate the first race's delayed timeout after the next race starts.
    service.request_finish("room", 1);
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    let types: Vec<String> = std::iter::from_fn(|| messages.try_recv().ok())
        .map(|message| {
            serde_json::from_str::<serde_json::Value>(&message).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(types.iter().filter(|kind| *kind == "FINISH").count(), 1);
    assert!(service.start_race("room", host).is_err());
    service.handle_brake("room", host).unwrap();

    service.start_race("room", host).unwrap();
    service.request_finish("room", 3);
    assert!(service.start_race("room", host).is_err());
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    assert!(service.start_race("room", host).is_ok());
}

#[tokio::test(start_paused = true)]
async fn scheduled_finish_tasks_do_not_affect_later_races() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(repository, publisher.clone()));
    let mut messages = publisher.subscribe("room");
    let host = service.new_connection();
    let player = service.new_connection();
    service.join_room("room", host, "Ali".into()).unwrap();
    service.start_race("room", host).unwrap();
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    service.handle_brake("room", host).unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(1)).await;

    service.join_room("room", player, "Ayşe".into()).unwrap();
    service.start_race("room", host).unwrap();
    service
        .handle_reaction("room", host, reaction("Ali"))
        .unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(13)).await;
    tokio::task::yield_now().await;
    let finishes = std::iter::from_fn(|| messages.try_recv().ok())
        .filter(|message| {
            serde_json::from_str::<serde_json::Value>(message).unwrap()["type"] == "FINISH"
        })
        .count();
    assert_eq!(finishes, 1);
    assert!(service.start_race("room", host).is_err());
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    let finish: serde_json::Value = serde_json::from_str(&messages.try_recv().unwrap()).unwrap();
    assert_eq!(finish["type"], "FINISH");
    assert!(service.start_race("room", host).is_ok());
}

#[tokio::test]
async fn host_transfer_and_room_cleanup() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    let publisher = Arc::new(BroadcastRoomPublisher::default());
    let service = Arc::new(RaceService::new(repository, publisher.clone()));
    let mut messages = publisher.subscribe("room");
    let first = service.new_connection();
    let second = service.new_connection();
    service.join_room("room", first, "Ali".into()).unwrap();
    service.join_room("room", second, "Ayşe".into()).unwrap();
    service.start_race("room", first).unwrap();
    service.leave_room("room", first);
    let updates: Vec<serde_json::Value> = std::iter::from_fn(|| messages.try_recv().ok())
        .map(|message| serde_json::from_str(&message).unwrap())
        .collect();
    assert_eq!(updates.last().unwrap()["playerName"], "Ayşe");
    assert!(service.start_race("room", second).is_err());
    service.leave_room("room", second);
    let new_host = service.new_connection();
    service.join_room("room", new_host, "Ali".into()).unwrap();
    assert!(service.start_race("room", new_host).is_ok());
}

#[test]
fn formats_results_by_absolute_reaction_time() {
    let results = format_results(vec![
        ReactionRequest {
            player_name: "Ali".to_string(),
            reaction_ms: 20,
            distance: 4.5,
        },
        ReactionRequest {
            player_name: "Ayşe".to_string(),
            reaction_ms: -5,
            distance: 3.2,
        },
    ]);
    assert_eq!(
        results,
        vec!["1. Ayşe: 5ms (Erken) - 3.2m", "2. Ali: 20ms (Geç) - 4.5m"]
    );
}

#[test]
fn formats_minimum_reaction_time_without_overflow() {
    let results = format_results(vec![ReactionRequest {
        player_name: "Ali".to_string(),
        reaction_ms: i64::MIN,
        distance: 1.0,
    }]);
    assert_eq!(results[0], "1. Ali: 9223372036854775808ms (Erken) - 1.0m");
}
