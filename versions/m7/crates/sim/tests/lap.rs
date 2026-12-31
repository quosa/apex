use apex_sim::{CarSpec, SIM_VERSION, Status, Track, replay};
use serde::Deserialize;

#[derive(Deserialize)]
struct Lap {
    sim_version: u32,
    ticks: u32,
    laps: Vec<u32>,
    hash: String,
    actions: Vec<f32>,
}

#[test]
fn the_recorded_lap_ends_in_the_same_state() {
    let lap: Lap = serde_json::from_str(include_str!("../../../fixtures/lap.json")).unwrap();
    assert_eq!(lap.sim_version, SIM_VERSION, "run `just record`");

    let world = replay(
        Track::circuit(),
        CarSpec::default(),
        &lap.actions,
        lap.ticks,
    );
    let car = &world.cars()[0];
    assert_eq!(car.status, Status::Driving);
    assert_eq!(car.laps.len(), 1);
    assert_eq!(car.laps, lap.laps);
    assert_eq!(format!("{:016x}", world.hash()), lap.hash);
}
