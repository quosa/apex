//! Writes fixtures/lap.json: a clean lap and a bit more, driven by following the centreline.
//! Run it with `just record` after a deliberate physics change.
use apex_sim::{Action, CarSpec, SIM_VERSION, Status, Track, World};

/// Aims at a point ahead, and brakes for the tightest corner within stopping distance.
fn follow_centreline(world: &World) -> Action {
    let (track, car) = (world.track(), &world.cars()[0]);
    let (state, spec) = (&car.state, &car.spec);
    let n = track.centre.len();
    let here = (car.distance / track.spacing()).round() as usize;

    let ahead = here + 2 + (state.speed * 0.35 / track.spacing()) as usize;
    let [x, y] = track.centre[ahead % n];
    let bearing = (y - state.y).atan2(x - state.x) - state.heading;
    let bearing = bearing.sin().atan2(bearing.cos());
    let reach = (x - state.x).hypot(y - state.y);
    let steer = (2.0 * spec.wheelbase * bearing.sin() / reach).atan() / spec.max_steer;

    let target = (0..40)
        .map(|k| {
            let [a, b] = [0, 1].map(|j| track.tangent[(here + k + j) % n]);
            let turn = (a[0] * b[1] - a[1] * b[0]).abs();
            let corner = 0.7 * spec.grip * track.spacing() / turn.max(1e-6);
            (corner + 2.0 * 0.7 * spec.braking * k as f64 * track.spacing()).sqrt()
        })
        .fold(f64::INFINITY, f64::min);
    Action::new(steer as f32, (0.5 * (target - state.speed)) as f32)
}

fn main() {
    let mut world = World::new(Track::circuit(), CarSpec::default());
    let mut actions = Vec::new();
    while world.lap_ticks(0) < 120 || world.cars()[0].laps.is_empty() {
        if world.decides_next() {
            let action = follow_centreline(&world);
            actions.extend([action.steer(), action.pedal()]);
            world.set_action(0, action);
        }
        world.tick();
        assert_eq!(world.cars()[0].status, Status::Driving, "crashed");
        assert!(world.now() < 20_000, "too slow");
    }
    let lap = serde_json::json!({
        "sim_version": SIM_VERSION,
        "ticks": world.now(),
        "laps": world.cars()[0].laps,
        "hash": format!("{:016x}", world.hash()),
        "actions": actions,
    });
    println!("{lap}");
}
