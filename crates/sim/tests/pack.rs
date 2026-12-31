//! Cars that see and touch each other.
use apex_sim::{
    Action, CAR_RANGE, CarSpec, OBSERVATION_SIZE, POLICY_SIZE, Policy, RAY_COUNT, Rng,
    SOLO_POLICY_SIZE, SOLO_SIZE, SPEED_SCALE, Status, Track, World, rule_based,
};

const AHEAD: usize = SOLO_SIZE + RAY_COUNT / 2;

fn race(cars: usize) -> World {
    World::race(Track::circuit(), &vec![CarSpec::default(); cars])
}

fn drive(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        if world.decides_next() {
            for car in 0..world.cars().len() {
                let action = rule_based(&world.observe(car));
                world.set_action(car, action);
            }
        }
        world.tick();
    }
}

/// Two cars on the start straight: one that is `gap` metres behind and faster.
fn chase(gap: f64, side: f64) -> World {
    let mut world = race(2);
    world.place(0, 40.0, 0.0, 10.0);
    let front = world.cars()[0].distance;
    world.place(1, front - gap, side, 20.0);
    world
}

#[test]
fn the_grid_stands_behind_the_line_without_touching() {
    let mut world = race(8);
    let places: Vec<_> = world.cars().iter().map(|car| car.distance).collect();
    assert!(places.is_sorted_by(|a, b| a > b), "{places:?}");
    assert!(places[0] <= 0.0 && places[7] > -60.0, "{places:?}");
    world.tick();
    for car in world.cars() {
        assert_eq!((car.status, car.caused), (Status::Driving, 0));
        assert_eq!(car.state.speed, 0.0);
    }
}

#[test]
fn a_ray_reports_how_near_a_car_is_and_how_fast_the_gap_closes() {
    let world = chase(20.0, 0.0);
    let [front, back] = [0, 1].map(|car| world.cars()[car].distance);
    let seen = world.observe(1);
    let gap = front - back - CarSpec::default().length / 2.0;
    assert!((f64::from(seen[AHEAD]) - (1.0 - gap / CAR_RANGE)).abs() < 0.01);
    assert!((f64::from(seen[AHEAD + RAY_COUNT]) - 10.0 / SPEED_SCALE).abs() < 0.01);
    // Nobody is in front of the first car, and it cannot see behind.
    assert_eq!(world.observe(0)[SOLO_SIZE..], [0.0; 26]);
    // The road looks the same with and without the other car.
    let state = world.cars()[1].state;
    let alone = apex_sim::observe(
        world.track(),
        &state,
        &CarSpec::default(),
        std::iter::empty(),
    );
    assert_eq!(seen[..SOLO_SIZE], alone[..SOLO_SIZE]);
}

#[test]
fn running_into_the_back_is_the_fault_of_the_one_behind_who_takes_the_whole_hit() {
    let mut world = chase(10.0, 0.0);
    let mut alone = World::rolling(Track::circuit(), CarSpec::default(), 11, 10.0);
    alone.place(0, 40.0, 0.0, 10.0);
    for _ in 0..60 {
        world.tick();
        alone.tick();
    }
    let [front, back] = [&world.cars()[0], &world.cars()[1]];
    assert_eq!((back.caused, back.suffered), (1, 0));
    assert_eq!((front.caused, front.suffered), (0, 1));
    assert_eq!(front.state, alone.cars()[0].state);
    assert!(back.state.speed < front.state.speed);
    assert!(front.distance - back.distance > CarSpec::default().length - 0.1);
}

#[test]
fn steering_into_a_neighbour_is_the_fault_of_the_one_who_steers() {
    for steers in [0, 1] {
        let mut world = race(2);
        world.place(0, 40.0, 1.5, 20.0);
        world.place(1, 40.0, -1.5, 20.0);
        let towards = if steers == 0 { -0.1 } else { 0.1 };
        world.set_action(steers, Action::new(towards, 0.3));
        world.set_action(1 - steers, Action::new(0.0, 0.3));
        for _ in 0..40 {
            world.tick();
        }
        assert!(world.cars()[steers].caused >= 1);
        assert_eq!(world.cars()[1 - steers].caused, 0);
    }
}

#[test]
fn cars_never_stay_inside_each_other() {
    // The faster a car, the further back it starts.
    let specs: Vec<_> = (0..8)
        .map(|i| CarSpec {
            acceleration: 6.0 + f64::from(i),
            ..CarSpec::default()
        })
        .collect();
    let mut world = World::race(Track::circuit(), &specs);
    let mut rng = Rng::new(5);
    let mut bumps = 0;
    for _ in 0..1200 {
        for car in 0..8 {
            let wish = rule_based(&world.observe(car));
            let jerk = rng.uniform(-0.2, 0.2) as f32;
            world.set_action(car, Action::new(wish.steer() + jerk, wish.pedal()));
        }
        world.tick();
        bumps = world.cars().iter().map(|car| car.caused).sum();
        let driving: Vec<_> = world
            .cars()
            .iter()
            .filter(|c| c.status == Status::Driving)
            .collect();
        for (i, a) in driving.iter().enumerate() {
            for b in &driving[..i] {
                let apart = (a.state.x - b.state.x).hypot(a.state.y - b.state.y);
                assert!(apart > 1.4, "{apart}");
            }
        }
        for car in world.cars() {
            assert!(car.state.speed.is_finite() && car.state.speed < 60.0);
        }
    }
    let suffered: u32 = world.cars().iter().map(|car| car.suffered).sum();
    assert!(bumps > 0);
    assert_eq!(bumps, suffered);
}

#[test]
fn a_crashed_car_is_neither_seen_nor_hit() {
    let mut world = chase(20.0, 0.0);
    world.place(0, 40.0, 0.0, 10.0);
    world.set_action(0, Action::new(1.0, 1.0));
    while world.cars()[0].status == Status::Driving {
        world.tick();
    }
    let wreck = world.cars()[0].distance;
    world.place(1, wreck - 20.0, 0.0, 20.0);
    assert_eq!(world.observe(1)[SOLO_SIZE..], [0.0; 26]);
}

#[test]
fn a_race_repeats_exactly() {
    let run = || {
        let mut world = race(8);
        drive(&mut world, 1500);
        world.hash()
    };
    assert_eq!(run(), run());
}

#[test]
fn a_driver_that_sees_only_the_road_gives_the_same_answers_with_more_inputs() {
    let mut rng = Rng::new(3);
    let solo: Vec<f32> = (0..SOLO_POLICY_SIZE)
        .map(|_| rng.uniform(-0.3, 0.3) as f32)
        .collect();
    let mut wide = Vec::new();
    let weights = 64 * SOLO_SIZE;
    for row in solo[..weights].chunks(SOLO_SIZE) {
        wide.extend_from_slice(row);
        wide.extend([0.0; OBSERVATION_SIZE - SOLO_SIZE]);
    }
    wide.extend_from_slice(&solo[weights..]);
    assert_eq!(wide.len(), POLICY_SIZE);
    let (solo, wide) = (Policy::new(solo).unwrap(), Policy::new(wide).unwrap());
    let seen = chase(20.0, 0.0).observe(1);
    assert!(seen[AHEAD] > 0.0);
    assert_eq!(solo.mean(&seen), wide.mean(&seen));
}
