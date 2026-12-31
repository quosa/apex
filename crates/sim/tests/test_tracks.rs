//! The 100 frozen tracks that judge every driver. Never train on them.
use std::collections::HashSet;

use apex_sim::{CarSpec, TICKS_PER_SECOND, Track, drive_lap, rule_based};
use serde::Deserialize;

/// The web page offers tracks 1 to 9999 to players.
const LAST_PLAYER_TRACK: u32 = 9999;

#[derive(Deserialize)]
struct TestTracks {
    tracks: Vec<TestTrack>,
}

#[derive(Deserialize)]
struct TestTrack {
    seed: u32,
    track: String,
}

fn test_tracks() -> Vec<TestTrack> {
    let text = include_str!("../../../eval/test_tracks.json");
    serde_json::from_str::<TestTracks>(text).unwrap().tracks
}

#[test]
fn the_test_tracks_have_not_changed() {
    let tracks = test_tracks();
    assert_eq!(tracks.len(), 100);
    assert_eq!(
        tracks
            .iter()
            .map(|t| &t.track)
            .collect::<HashSet<_>>()
            .len(),
        100
    );
    for TestTrack { seed, track } in tracks {
        assert!(seed > LAST_PLAYER_TRACK);
        let hash = format!("{:016x}", Track::generate(seed).hash());
        assert_eq!(hash, track, "The generator changed test track {seed}.");
    }
}

#[test]
fn the_rule_based_driver_finishes_at_least_95_test_tracks() {
    let tracks = test_tracks();
    let laps: Vec<(u32, Option<u32>)> = std::thread::scope(|scope| {
        let drive = |part: &[TestTrack]| {
            let lap = |t: &TestTrack| {
                (
                    t.seed,
                    drive_lap(Track::generate(t.seed), CarSpec::default(), rule_based),
                )
            };
            part.iter().map(lap).collect::<Vec<_>>()
        };
        let parts: Vec<_> = tracks
            .chunks(25)
            .map(|part| scope.spawn(move || drive(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    });
    let failed: Vec<u32> = laps
        .iter()
        .filter(|lap| lap.1.is_none())
        .map(|lap| lap.0)
        .collect();
    let ticks: Vec<u32> = laps.iter().filter_map(|lap| lap.1).collect();
    let average =
        f64::from(ticks.iter().sum::<u32>()) / ticks.len() as f64 / f64::from(TICKS_PER_SECOND);
    println!(
        "finished {} of 100, average lap {average:.2} s, failed {failed:?}",
        ticks.len()
    );
    assert!(ticks.len() >= 95, "failed on {failed:?}");
}
