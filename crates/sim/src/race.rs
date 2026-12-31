use alloc::{sync::Arc, vec, vec::Vec};

use crate::{CarSpec, LAP_LIMIT, Policy, Status, Track, World};

/// Learned drivers against each other, from a standing start on the grid.
#[derive(Clone, Debug)]
pub struct Race {
    world: World,
    /// One for each car. The first starts in front.
    drivers: Vec<Arc<Policy>>,
    laps: usize,
    finished: Vec<Option<u32>>,
}

impl Race {
    pub fn new(track: impl Into<Arc<Track>>, drivers: Vec<Arc<Policy>>, laps: usize) -> Self {
        let specs = vec![CarSpec::default(); drivers.len()];
        Self {
            world: World::race(track, &specs),
            finished: vec![None; drivers.len()],
            drivers,
            laps,
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// The tick at which each car finished.
    pub fn finished(&self) -> &[Option<u32>] {
        &self.finished
    }

    pub fn tick(&mut self) {
        if self.world.decides_next() {
            for (car, driver) in self.drivers.iter().enumerate() {
                if self.world.cars()[car].status == Status::Driving {
                    let action = driver.act(&self.world.observe(car));
                    self.world.set_action(car, action);
                }
            }
        }
        self.world.tick();
        for (car, finished) in self.world.cars().iter().zip(&mut self.finished) {
            if finished.is_none() && car.laps.len() >= self.laps {
                *finished = Some(self.world.now());
            }
        }
    }

    /// Whether every car has finished or crashed, or it takes too long.
    pub fn over(&self) -> bool {
        let done = |(car, finished): (&crate::Car, &Option<u32>)| {
            finished.is_some() || car.status == Status::Crashed
        };
        self.world.cars().iter().zip(&self.finished).all(done)
            || self.world.now() >= LAP_LIMIT * self.laps as u32
    }

    /// The cars from first to last: those that finished by time, the others by distance.
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.drivers.len()).collect();
        let distance = |car: usize| self.world.cars()[car].distance;
        order.sort_by(|&a, &b| match (self.finished[a], self.finished[b]) {
            (Some(one), Some(other)) if one != other => one.cmp(&other),
            (Some(_), None) => core::cmp::Ordering::Less,
            (None, Some(_)) => core::cmp::Ordering::Greater,
            _ => distance(b).total_cmp(&distance(a)),
        });
        order
    }
}
