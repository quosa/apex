use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    seed: u32,
    rounds: u32,
    hash: String,
}

#[test]
fn matches_the_shared_fixture() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../fixtures/fingerprint.json")).unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let hash = format!("{:016x}", apex_sim::fingerprint(case.seed, case.rounds));
        assert_eq!(hash, case.hash, "seed {}", case.seed);
    }
}
