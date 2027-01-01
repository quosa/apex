use core::iter::empty;

use apex_sim::{
    CarSpec, CarState, HALF_WIDTH, RAY_ANGLES, RAY_RANGE, Rng, SIM_VERSION, Status, Track, World,
    drive_lap, observe, rays, replay, rule_based,
};
use serde::Deserialize;

/// Checks a track from its points alone, without the checks in the generator.
fn assert_drivable(track: &Track, name: &str) {
    let n = track.centre.len();
    let gap = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    for i in 0..n {
        let next = (i + 1) % n;
        let [a, b, c] = [i + n - 1, i, i + 1].map(|j| track.centre[j % n]);
        let (p, q) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let turn = (p[0] * q[1] - p[1] * q[0]).atan2(p[0] * q[0] + p[1] * q[1]);
        assert!(track.spacing() / turn.abs() > 10.0, "{name}: tight at {i}");
        assert!((gap(track.centre[i], track.centre[next]) - track.spacing()).abs() < 0.2);
        for j in 0..i {
            let along = (i - j).min(n - i + j) as f64 * track.spacing();
            let space = gap(track.centre[i], track.centre[j]);
            assert!(
                along <= 45.0 || space >= 2.0 * HALF_WIDTH + 4.0,
                "{name}: overlap {i}, {j}"
            );
        }
    }
}

#[test]
fn a_thousand_generated_tracks_are_drivable() {
    std::thread::scope(|scope| {
        for part in 0..4 {
            scope.spawn(move || {
                for seed in (part..1000).step_by(4) {
                    let track = Track::generate(seed);
                    assert_drivable(&track, &format!("seed {seed}"));
                    assert!((400.0..2000.0).contains(&track.length), "{}", track.length);
                }
            });
        }
    });
    assert_drivable(&Track::circuit(), "circuit");
}

#[test]
fn tracks_run_both_ways_round_and_start_on_a_straight() {
    let mut left = 0;
    for seed in 0..200 {
        let track = Track::generate(seed);
        let area: f64 = (0..track.centre.len())
            .map(|i| {
                let (a, b) = (track.centre[i], track.centre[(i + 1) % track.centre.len()]);
                a[0] * b[1] - a[1] * b[0]
            })
            .sum();
        left += usize::from(area > 0.0);

        // Without steering, a car gets at least 25 m from the line.
        let ahead = (25.0 / track.spacing()) as usize;
        let ([x, y], [tx, ty], [px, py]) = (track.centre[0], track.tangent[0], track.centre[ahead]);
        let sideways = (py - y) * tx - (px - x) * ty;
        assert!(sideways.abs() < 4.0, "seed {seed}: {sideways}");
    }
    assert!((70..130).contains(&left), "{left} of 200 run to the left");
}

/// Straight along x for 1.8 km, with the start in the middle of nowhere near a bend.
fn corridor() -> Track {
    Track::from_control_points(&[
        [900.0, 0.0],
        [1200.0, 0.0],
        [1500.0, 0.0],
        [1800.0, 0.0],
        [2100.0, 300.0],
        [1800.0, 600.0],
        [0.0, 600.0],
        [-300.0, 300.0],
        [0.0, 0.0],
        [300.0, 0.0],
        [600.0, 0.0],
    ])
}

#[test]
fn rays_match_hand_calculated_distances_in_a_straight_corridor() {
    let track = corridor();
    for (y, degrees) in [
        (0.0, 0.0_f64),
        (2.5, 0.0),
        (-1.0, 12.0),
        (3.0, -40.0),
        (0.0, 180.0),
    ] {
        let heading = degrees.to_radians();
        let state = CarState {
            x: 900.0,
            y,
            heading,
            ..CarState::default()
        };
        for (angle, distance) in RAY_ANGLES.iter().zip(rays(&track, &state)) {
            // A wall at y = ±6 is hit after climbing (wall - y) at the sine of the angle.
            let climb = (angle + heading).sin();
            let wall = if climb > 0.0 { HALF_WIDTH } else { -HALF_WIDTH };
            let expected = ((wall - y) / climb).abs().min(RAY_RANGE);
            assert!(
                (distance - expected).abs() < 1e-6,
                "{angle}: {distance}, not {expected}"
            );
        }
    }
}

#[test]
fn the_observation_is_scaled_as_in_the_plan() {
    let spec = CarSpec::default();
    let state = CarState {
        x: 900.0,
        speed: 25.0,
        steer: -0.25,
        ..CarState::default()
    };
    let seen = observe(&corridor(), &state, &spec, empty());
    assert_eq!(seen.len(), 42);
    assert_eq!(seen[16..], [0.0; 26], "nobody else is there");
    assert_eq!(seen[6], 1.0, "nothing within range straight ahead");
    assert!((seen[12] - (6.0 / 100_f64.to_radians().sin() / 120.0) as f32).abs() < 1e-6);
    assert_eq!(seen[13..16], [0.5, -0.5, 1.0]);

    let slow = CarState {
        speed: 5.0,
        ..state
    };
    let grip = 25.0 * 0.25_f64.tan() / 2.6 / 14.0;
    assert!((observe(&corridor(), &slow, &spec, empty())[15] - grip as f32).abs() < 1e-6);
}

#[test]
fn a_lap_of_progress_equals_the_track_length() {
    // A point that follows the road well off the centreline must neither lose metres
    // nor jump to a neighbouring stretch.
    for seed in 0..100 {
        let track = Track::generate(seed);
        let n = track.centre.len();
        for side in [-4.0, 0.0, 4.0] {
            let at = |step: usize| {
                let (i, part) = (step / 8, (step % 8) as f64 / 8.0);
                let point = |i: usize| {
                    let ([x, y], [tx, ty]) = (track.centre[i % n], track.tangent[i % n]);
                    [x - ty * side, y + tx * side]
                };
                let (a, b) = (point(i), point(i + 1));
                [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
            };
            let mut position = track.project(at(0), 0);
            let mut metres = 0.0;
            for step in 1..=8 * n {
                let next = track.project(at(step), position.index);
                let gained = track.progress(position, next);
                assert!(gained.abs() < 4.0, "seed {seed}: jumped {gained} m");
                metres += gained;
                position = next;
            }
            assert!(
                (metres / track.length - 1.0).abs() < 0.01,
                "seed {seed}: {metres}"
            );
        }
    }
}

#[test]
fn the_grid_returns_exactly_the_distances_of_a_full_search() {
    let mut rng = Rng::new(4);
    let mut hits = 0;
    for seed in 0..100 {
        let track = Track::generate(seed);
        for _ in 0..500 {
            // Anywhere near the track, on it or not, and now and then along an axis.
            let near = track.centre[(rng.next_u64() % 256) as usize];
            let from = near.map(|value| value + rng.uniform(-30.0, 30.0));
            let angle = match rng.next_u64() % 10 {
                0 => (rng.next_u64() % 4) as f64 * core::f64::consts::FRAC_PI_2,
                _ => rng.uniform(-4.0, 4.0),
            };
            let direction = [angle.cos(), angle.sin()];
            let expected = track.cast_all(from, direction, RAY_RANGE);
            assert_eq!(
                track.cast(from, direction, RAY_RANGE),
                expected,
                "{seed} {from:?} {angle}"
            );
            hits += usize::from(expected < RAY_RANGE);
        }
        for direction in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]] {
            let from = track.centre[(rng.next_u64() % 256) as usize];
            let expected = track.cast_all(from, direction, RAY_RANGE);
            assert_eq!(track.cast(from, direction, RAY_RANGE), expected);
        }
    }
    assert!(hits > 25_000, "only {hits} rays hit anything");
}

#[test]
fn a_rolling_start_counts_its_lap_from_there() {
    let mut world = World::rolling(Track::circuit(), CarSpec::default(), 100, 12.0);
    assert_eq!(world.cars()[0].state.speed, 12.0);
    while world.cars()[0].laps.is_empty() {
        if world.decides_next() {
            let action = rule_based(&world.observe(0));
            world.set_action(0, action);
        }
        world.tick();
        assert_eq!(world.cars()[0].status, Status::Driving);
    }
    let (state, [x, y]) = (world.cars()[0].state, world.track().centre[100]);
    assert!((state.x - x).hypot(state.y - y) < 8.0);
}

#[derive(Deserialize)]
struct Lap {
    laps: Vec<u32>,
    actions: Vec<f32>,
}

#[test]
fn a_driven_lap_ends_at_the_line() {
    let lap: Lap = serde_json::from_str(include_str!("../../../fixtures/lap.json")).unwrap();
    let world = replay(
        Track::circuit(),
        CarSpec::default(),
        &lap.actions,
        lap.laps[0],
    );
    let (car, track) = (&world.cars()[0], world.track());
    assert_eq!(car.status, Status::Driving);
    let ([x, y], [tx, ty]) = (track.centre[0], track.tangent[0]);
    let past_line = (car.state.x - x) * tx + (car.state.y - y) * ty;
    assert!(past_line.abs() < 0.01 * track.length, "{past_line}");
}

#[derive(Deserialize)]
struct Tracks {
    sim_version: u32,
    tracks: Vec<TrackCase>,
}

#[derive(Deserialize)]
struct TrackCase {
    seed: u32,
    hash: String,
    observation: Vec<f32>,
    rule_lap: Option<u32>,
}

#[test]
fn generated_tracks_and_observations_match_the_shared_fixture() {
    let fixture: Tracks =
        serde_json::from_str(include_str!("../../../fixtures/tracks.json")).unwrap();
    assert_eq!(fixture.sim_version, SIM_VERSION, "run `just record`");
    for case in fixture.tracks {
        let world = World::new(Track::generate(case.seed), CarSpec::default());
        assert_eq!(format!("{:016x}", world.track().hash()), case.hash);
        assert_eq!(
            world.observe(0).to_vec(),
            case.observation,
            "seed {}",
            case.seed
        );
        let lap = drive_lap(Track::generate(case.seed), CarSpec::default(), rule_based);
        assert_eq!(lap, case.rule_lap, "seed {}", case.seed);
    }
}
