//! Drivers that learned in train/. Each training run used another seed.
use apex_sim::{CarSpec, Crowd, POLICY_SIZE, Policy, Rng, SIM_VERSION, Track, drive_lap};
use serde::Deserialize;

#[derive(Deserialize)]
struct Learned {
    sim_version: u32,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    run: String,
    lap: u32,
    policy: Vec<f32>,
}

fn runs() -> Vec<Run> {
    let text = include_str!("../../../fixtures/learned.json");
    let learned: Learned = serde_json::from_str(text).unwrap();
    assert_eq!(learned.sim_version, SIM_VERSION, "train again");
    learned.runs
}

#[test]
fn three_training_runs_each_finish_the_circuit_faster_than_the_rule() {
    let rule = drive_lap(Track::circuit(), CarSpec::default(), apex_sim::rule_based).unwrap();
    let runs = runs();
    assert_eq!(runs.len(), 3);
    assert!(runs[0].policy != runs[1].policy && runs[1].policy != runs[2].policy);
    for Run { run, lap, policy } in runs {
        let policy = Policy::new(policy).unwrap();
        let driven = drive_lap(Track::circuit(), CarSpec::default(), |seen| {
            policy.act(seen)
        });
        assert_eq!(driven, Some(lap), "{run}");
        assert!(lap < rule, "{run}");
    }
}

#[test]
fn a_crowd_repeats_exactly_and_its_cars_vary() {
    let drive = |seed| {
        let policy = Policy::new(runs().remove(0).policy).unwrap();
        let mut crowd = Crowd::new(Track::circuit(), policy, 8, seed);
        while !crowd.over() {
            crowd.tick();
        }
        crowd
    };
    let (first, second, other) = (drive(1), drive(1), drive(2));
    assert_eq!(first.world().hash(), second.world().hash());
    assert_ne!(first.world().hash(), other.world().hash());
    let cars = first.world().cars();
    assert_ne!(cars[1].state, cars[2].state);
    assert_eq!(cars[0].laps[0], other.world().cars()[0].laps[0]);
}

#[test]
fn a_policy_needs_the_right_amount_of_numbers() {
    assert!(Policy::new(vec![0.0; POLICY_SIZE]).is_some());
    assert!(Policy::new(vec![0.0; POLICY_SIZE - 1]).is_none());
    assert!(Policy::new(vec![f32::NAN; POLICY_SIZE]).is_none());
}

#[test]
fn normal_numbers_have_the_right_mean_and_spread() {
    let mut rng = Rng::new(1);
    let draws: Vec<f64> = (0..100_000).map(|_| rng.normal()).collect();
    let mean = draws.iter().sum::<f64>() / draws.len() as f64;
    let variance = draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / draws.len() as f64;
    assert!(mean.abs() < 0.01 && (variance - 1.0).abs() < 0.02);
}
