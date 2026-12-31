use alloc::{sync::Arc, vec::Vec};

use crate::{CarSpec, LAP_LIMIT, Policy, Rng, Status, TICKS_PER_SECOND, Track, World};

/// A crowd whose leader gains less than `LEAST_GAIN` metres in this time is going nowhere.
const PATIENCE: u32 = 5 * TICKS_PER_SECOND;
const LEAST_GAIN: f64 = 10.0;
/// After the first car has finished, the others get this long.
const LAST_CALL: u32 = 10 * TICKS_PER_SECOND;

/// Many cars that share one policy and start together, as a picture of its training.
/// The first car drives at its best; the others vary what they do, as they train.
#[derive(Clone, Debug)]
pub struct Crowd {
    world: World,
    policy: Policy,
    /// One for each car, so that a crash does not change what the others do.
    rngs: Vec<Rng>,
    furthest: f64,
    furthest_at: u32,
}

impl Crowd {
    pub fn new(track: impl Into<Arc<Track>>, policy: Policy, cars: usize, seed: u64) -> Self {
        let mut seeder = Rng::new(seed);
        Self {
            world: World::crowd(track, CarSpec::default(), cars),
            policy,
            rngs: (0..cars).map(|_| Rng::new(seeder.next_u64())).collect(),
            furthest: 0.0,
            furthest_at: 0,
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn tick(&mut self) {
        if self.world.decides_next() {
            for (i, rng) in self.rngs.iter_mut().enumerate() {
                if self.world.cars()[i].status == Status::Crashed {
                    continue;
                }
                let seen = self.world.observe(i);
                let action = if i == 0 {
                    self.policy.act(&seen)
                } else {
                    self.policy.explore(&seen, rng)
                };
                self.world.set_action(i, action);
            }
        }
        self.world.tick();
        let lead = self.world.cars().iter().map(|car| car.distance);
        let lead = lead.fold(0.0, f64::max);
        if lead >= self.furthest + LEAST_GAIN {
            self.furthest = lead;
            self.furthest_at = self.world.now();
        }
    }

    /// Whether every car has crashed or finished a lap, or it is not worth waiting for more.
    pub fn over(&self) -> bool {
        let done = |car: &crate::Car| car.status == Status::Crashed || !car.laps.is_empty();
        let (cars, now) = (self.world.cars(), self.world.now());
        let first = cars.iter().filter_map(|car| car.laps.first()).min();
        cars.iter().all(done)
            || first.is_some_and(|first| now >= first + LAST_CALL)
            || now >= LAP_LIMIT
            || now - self.furthest_at >= PATIENCE
    }

    /// How far each car got, as a share of a lap: 1 if it finished.
    pub fn reached(&self) -> Vec<f64> {
        let length = self.world.track().length;
        let share = |car: &crate::Car| (car.distance / length).clamp(0.0, 1.0);
        self.world.cars().iter().map(share).collect()
    }
}
