use apex_sim::{Action, CarSpec, HALF_WIDTH, Status, Track, World, steer_for_stick};

/// Straight for the first 1.4 km, long enough to reach top speed.
fn straight() -> Track {
    Track::from_control_points(&[
        [200.0, 0.0],
        [500.0, 0.0],
        [1000.0, 0.0],
        [1500.0, 0.0],
        [2000.0, 0.0],
        [2300.0, 300.0],
        [2000.0, 600.0],
        [0.0, 600.0],
        [-300.0, 300.0],
        [0.0, 0.0],
        [100.0, 0.0],
    ])
}

fn drive(world: &mut World, steer: f32, pedal: f32, ticks: u32) {
    world.set_action(0, Action::new(steer, pedal));
    for _ in 0..ticks {
        world.tick();
    }
}

#[test]
fn acceleration_top_speed_and_braking_match_the_plan() {
    let mut world = World::new(straight(), CarSpec::default());
    drive(&mut world, 0.0, 1.0, 60);
    assert!((world.cars()[0].state.speed - 8.0).abs() < 0.1);
    drive(&mut world, 0.0, 1.0, 27 * 60);
    let speed = world.cars()[0].state.speed;
    assert!((49.0..50.0).contains(&speed), "{speed}");

    let before = world.cars()[0].state.x;
    drive(&mut world, 0.0, -1.0, 4 * 60);
    let car = &world.cars()[0];
    assert_eq!(car.state.speed, 0.0);
    // Integrating v/(14 + 0.0032 v²) from 50 m/s to 0 gives 70.7 m.
    assert!(
        (car.state.x - before - 70.7).abs() < 2.0,
        "{}",
        car.state.x - before
    );
    assert_eq!(car.status, Status::Driving);
}

#[test]
fn grip_limits_the_turn_rate() {
    let mut world = World::new(straight(), CarSpec::default());
    drive(&mut world, 0.0, 1.0, 5 * 60);
    drive(&mut world, 1.0, 0.0, 12);
    let before = world.cars()[0].state;
    world.tick();
    let after = world.cars()[0].state;
    let sideways = (after.heading - before.heading) * 60.0 * after.speed;
    assert!((sideways - 14.0).abs() < 1e-6, "{sideways}");
    assert!(after.heading > 0.0, "positive steering turns left");
}

#[test]
fn an_action_waits_for_the_next_decision() {
    let mut world = World::new(straight(), CarSpec::default());
    world.tick();
    drive(&mut world, 0.0, 1.0, 3);
    assert_eq!(world.cars()[0].state.speed, 0.0);
    world.tick();
    assert!(world.cars()[0].state.speed > 0.0);
}

#[test]
fn a_car_that_leaves_the_track_stops_there() {
    let mut world = World::new(straight(), CarSpec::default());
    drive(&mut world, 0.05, 1.0, 5 * 60);
    let car = world.cars()[0].clone();
    assert_eq!(car.status, Status::Crashed);
    // The first corner to cross the edge is about a metre from the car's centre line.
    assert!((4.0..HALF_WIDTH).contains(&car.state.y), "{}", car.state.y);
    drive(&mut world, 0.0, 1.0, 60);
    assert_eq!(world.cars()[0].state, car.state);
}

#[test]
fn bad_input_is_harmless() {
    let action = Action::new(f32::NAN, 9.0);
    assert_eq!((action.steer(), action.pedal()), (0.0, 1.0));
}

#[test]
fn full_stick_reaches_the_grip_limit_at_any_speed() {
    let spec = CarSpec::default();
    for speed in [8.0, 20.0, 50.0] {
        let steer = f64::from(steer_for_stick(1.0, speed, &spec)) * spec.max_steer;
        let sideways = speed * speed * steer.tan() / spec.wheelbase;
        assert!(
            sideways < -0.99 * spec.grip || steer <= -spec.max_steer,
            "{speed}"
        );
        assert!(sideways > -1.31 * spec.grip, "{speed}");
    }
}

#[test]
fn the_circuit_is_drivable() {
    let track = Track::circuit();
    let n = track.centre.len();
    let gap = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    assert!((700.0..1200.0).contains(&track.length), "{}", track.length);
    for i in 0..n {
        let (a, b) = (track.tangent[i], track.tangent[(i + 1) % n]);
        let turn = (a[0] * b[1] - a[1] * b[0]).asin().abs();
        assert!(track.spacing() / turn > 10.0, "corner too tight at {i}");
        assert!((gap(track.centre[i], track.centre[(i + 1) % n]) - track.spacing()).abs() < 0.1);
        for j in 0..n {
            let along = i.abs_diff(j).min(n - i.abs_diff(j)) as f64 * track.spacing();
            let space = gap(track.centre[i], track.centre[j]);
            assert!(
                along < 45.0 || space > 2.0 * HALF_WIDTH + 4.0,
                "overlap at {i}, {j}"
            );
        }
    }
}
