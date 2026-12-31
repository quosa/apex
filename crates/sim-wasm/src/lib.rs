//! Browser binding. Translation only; behaviour belongs in `apex-sim`.
use std::sync::Arc;

use apex_sim::{Action, CarSpec, Crowd, Policy, Race, Status, Track, World};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_name = simVersion)]
pub fn sim_version() -> u32 {
    apex_sim::SIM_VERSION
}

#[wasm_bindgen(js_name = ticksPerSecond)]
pub fn ticks_per_second() -> u32 {
    apex_sim::TICKS_PER_SECOND
}

/// Hashes cross to JavaScript as text, since a number there cannot hold 64 bits.
#[wasm_bindgen]
pub fn fingerprint(seed: u32, rounds: u32) -> String {
    hex(apex_sim::fingerprint(seed, rounds))
}

/// Radians from the car's nose, from right to left.
#[wasm_bindgen(js_name = rayAngles)]
pub fn ray_angles() -> Vec<f64> {
    apex_sim::RAY_ANGLES.to_vec()
}

/// The generated track with this seed, or the hand-drawn circuit without one.
fn track(seed: Option<u32>) -> Track {
    seed.map_or_else(Track::circuit, Track::generate)
}

/// Ticks the rule-based driver needs for a lap from a standing start, if it finishes one.
#[wasm_bindgen(js_name = ruleLap)]
pub fn rule_lap(seed: Option<u32>) -> Option<u32> {
    apex_sim::drive_lap(track(seed), CarSpec::default(), apex_sim::rule_based)
}

/// A driver that learned, from the numbers in driver.json.
#[wasm_bindgen]
pub struct Driver(Policy);

#[wasm_bindgen]
impl Driver {
    #[wasm_bindgen(constructor)]
    pub fn new(policy: Vec<f32>) -> Result<Self, JsError> {
        Policy::new(policy)
            .map(Self)
            .ok_or_else(|| JsError::new("not a valid policy"))
    }

    /// Ticks it needs for a lap from a standing start, if it finishes one.
    pub fn lap(&self, seed: Option<u32>) -> Option<u32> {
        apex_sim::drive_lap(track(seed), CarSpec::default(), |seen| self.0.act(seen))
    }
}

/// A world plus a recording of what was done in it.
#[wasm_bindgen]
pub struct Game {
    world: World,
    recording: Vec<f32>,
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: Option<u32>) -> Self {
        Self {
            world: World::new(track(seed), CarSpec::default()),
            recording: Vec::new(),
        }
    }

    /// Repeats a recording and returns the world it ends in.
    pub fn replay(seed: Option<u32>, actions: Vec<f32>, ticks: u32) -> Self {
        Self {
            world: apex_sim::replay(track(seed), CarSpec::default(), &actions, ticks),
            recording: actions,
        }
    }

    /// Sets the player's controls. `stick`: left (-1) to right (1). `pedal`: brake (-1) to gas (1).
    pub fn control(&mut self, stick: f32, pedal: f32) {
        let car = &self.world.cars()[0];
        let steer = apex_sim::steer_for_stick(stick, car.state.speed, &car.spec);
        self.world.set_action(0, Action::new(steer, pedal));
    }

    /// Lets the rule-based driver set the controls.
    #[wasm_bindgen(js_name = controlByRule)]
    pub fn control_by_rule(&mut self) {
        if self.world.decides_next() {
            let action = apex_sim::rule_based(&self.world.observe(0));
            self.world.set_action(0, action);
        }
    }

    /// Lets a learned driver set the controls.
    #[wasm_bindgen(js_name = controlByDriver)]
    pub fn control_by_driver(&mut self, driver: &Driver) {
        if self.world.decides_next() {
            let action = driver.0.act(&self.world.observe(0));
            self.world.set_action(0, action);
        }
    }

    /// Advances the world by one physics step.
    pub fn tick(&mut self) {
        let decides = self.world.decides_next();
        self.world.tick();
        if decides {
            let action = self.world.cars()[0].action();
            self.recording.extend([action.steer(), action.pedal()]);
        }
    }

    pub fn now(&self) -> u32 {
        self.world.now()
    }

    /// For each car: x, y, heading, steering angle, speed, share of grip in use, 1 if crashed.
    pub fn cars(&self) -> Vec<f64> {
        fields(&self.world)
    }

    /// Ticks taken by each lap the player finished.
    pub fn laps(&self) -> Vec<u32> {
        self.world.cars()[0].laps.clone()
    }

    #[wasm_bindgen(js_name = lapTicks)]
    pub fn lap_ticks(&self) -> u32 {
        self.world.lap_ticks(0)
    }

    pub fn recording(&self) -> Vec<f32> {
        self.recording.clone()
    }

    pub fn hash(&self) -> String {
        hex(self.world.hash())
    }

    #[wasm_bindgen(js_name = trackHash)]
    pub fn track_hash(&self) -> String {
        hex(self.world.track().hash())
    }

    /// Metres to the nearest edge along each of `rayAngles`, from the player's car.
    pub fn rays(&self) -> Vec<f64> {
        apex_sim::rays(self.world.track(), &self.world.cars()[0].state).to_vec()
    }

    /// The numbers a driver would get.
    pub fn observation(&self) -> Vec<f32> {
        self.world.observe(0).to_vec()
    }

    /// Metres the player has driven along the centreline since the start.
    pub fn distance(&self) -> f64 {
        self.world.cars()[0].distance
    }

    #[wasm_bindgen(js_name = trackLength)]
    pub fn track_length(&self) -> f64 {
        self.world.track().length
    }

    /// Track outlines as x, y pairs.
    pub fn centre(&self) -> Vec<f64> {
        self.world.track().centre.as_flattened().to_vec()
    }

    pub fn left(&self) -> Vec<f64> {
        self.world.track().left.as_flattened().to_vec()
    }

    pub fn right(&self) -> Vec<f64> {
        self.world.track().right.as_flattened().to_vec()
    }

    /// Length, width and wheelbase of the player's car.
    #[wasm_bindgen(js_name = carSize)]
    pub fn car_size(&self) -> Vec<f64> {
        let spec = &self.world.cars()[0].spec;
        vec![spec.length, spec.width, spec.wheelbase]
    }
}

fn fields(world: &World) -> Vec<f64> {
    let fields = |car: &apex_sim::Car| {
        let state = &car.state;
        let crashed = f64::from(car.status == Status::Crashed);
        let grip = state.grip_used(&car.spec);
        [
            state.x,
            state.y,
            state.heading,
            state.steer,
            state.speed,
            grip,
            crashed,
        ]
    };
    world.cars().iter().flat_map(fields).collect()
}

/// Many cars on one track that share one learned policy.
#[wasm_bindgen]
pub struct Swarm(Crowd);

#[wasm_bindgen]
impl Swarm {
    #[wasm_bindgen(constructor)]
    pub fn new(
        track_seed: Option<u32>,
        policy: Vec<f32>,
        cars: usize,
        seed: u32,
    ) -> Result<Self, JsError> {
        let policy = Policy::new(policy).ok_or_else(|| JsError::new("not a valid policy"))?;
        Ok(Self(Crowd::new(
            track(track_seed),
            policy,
            cars,
            seed.into(),
        )))
    }

    pub fn tick(&mut self) {
        self.0.tick();
    }

    /// Whether every car has crashed or finished a lap, or it is not worth waiting for more.
    pub fn over(&self) -> bool {
        self.0.over()
    }

    pub fn now(&self) -> u32 {
        self.0.world().now()
    }

    /// The same numbers for each car as `Game.cars`.
    pub fn cars(&self) -> Vec<f64> {
        fields(self.0.world())
    }

    /// How far each car got, as a share of a lap: 1 if it finished.
    pub fn reached(&self) -> Vec<f64> {
        self.0.reached()
    }

    /// Ticks of each car's first lap, or 0 if it has not finished one.
    #[wasm_bindgen(js_name = firstLaps)]
    pub fn first_laps(&self) -> Vec<u32> {
        let first = |car: &apex_sim::Car| car.laps.first().copied().unwrap_or(0);
        self.0.world().cars().iter().map(first).collect()
    }
}

/// A race of 8 cars between two drivers, who take turns on the starting grid.
#[wasm_bindgen]
pub struct Duel(Race);

#[wasm_bindgen]
impl Duel {
    /// Cars 0, 2, 4 and 6 are driven by `even`, which starts in front, the others by `odd`.
    #[wasm_bindgen(constructor)]
    pub fn new(track_seed: Option<u32>, even: &Driver, odd: &Driver, laps: usize) -> Self {
        let drivers = [&even.0, &odd.0].map(|policy| Arc::new(policy.clone()));
        let grid = (0..8).map(|car| drivers[car % 2].clone()).collect();
        Self(Race::new(track(track_seed), grid, laps))
    }

    pub fn tick(&mut self) {
        self.0.tick();
    }

    pub fn over(&self) -> bool {
        self.0.over()
    }

    pub fn now(&self) -> u32 {
        self.0.world().now()
    }

    /// The same numbers for each car as `Game.cars`.
    pub fn cars(&self) -> Vec<f64> {
        fields(self.0.world())
    }

    /// The cars from first to last.
    pub fn order(&self) -> Vec<usize> {
        self.0.order()
    }

    /// Laps that each car has finished.
    pub fn laps(&self) -> Vec<usize> {
        let cars = self.0.world().cars();
        cars.iter().map(|car| car.laps.len()).collect()
    }

    /// Bumps that each car was to blame for.
    pub fn bumps(&self) -> Vec<u32> {
        let cars = self.0.world().cars();
        cars.iter().map(|car| car.caused).collect()
    }

    pub fn hash(&self) -> String {
        hex(self.0.world().hash())
    }
}

fn hex(hash: u64) -> String {
    format!("{hash:016x}")
}
