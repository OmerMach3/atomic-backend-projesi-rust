use std::sync::{Arc, Barrier};

use super::InMemoryRaceRepository;
use crate::{application::ports::RaceRepository, domain::models::ReactionRequest};

#[test]
fn concurrent_starts_and_duplicate_results_are_atomic() {
    let repository = Arc::new(InMemoryRaceRepository::default());
    repository.add_player("room", 1, "Ali".into()).unwrap();
    let barrier = Arc::new(Barrier::new(8));
    let starts = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let repository = Arc::clone(&repository);
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    barrier.wait();
                    repository.start_race("room", 1).is_ok()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .filter(|success| *success)
            .count()
    });
    assert_eq!(starts, 1);
    let barrier = Arc::new(Barrier::new(8));
    let accepted = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let repository = Arc::clone(&repository);
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    barrier.wait();
                    repository
                        .add_reaction(
                            "room",
                            1,
                            ReactionRequest {
                                player_name: "Ali".into(),
                                reaction_ms: 1,
                                distance: 1.0,
                            },
                        )
                        .is_ok()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .filter(|success| *success)
            .count()
    });
    assert_eq!(accepted, 1);
}
