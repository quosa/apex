//! Writes fixtures/tracks.json: some generated tracks, what a car sees at the
//! start, and the ticks the rule-based driver needs for a lap.
use apex_sim::{CarSpec, SIM_VERSION, Track, World, drive_lap, rule_based};

fn main() {
    let tracks: Vec<_> = [0, 1, 2, 77, 5000, u32::MAX]
        .map(|seed| {
            let world = World::new(Track::generate(seed), CarSpec::default());
            serde_json::json!({
                "seed": seed,
                "hash": format!("{:016x}", world.track().hash()),
                "observation": world.observe(0).to_vec(),
                "rule_lap": drive_lap(Track::generate(seed), CarSpec::default(), rule_based),
            })
        })
        .into();
    let fixture = serde_json::json!({ "sim_version": SIM_VERSION, "tracks": tracks });
    println!("{}", serde_json::to_string_pretty(&fixture).unwrap());
}
