use alloc::{sync::Arc, vec, vec::Vec};

use crate::{
    Action, CarSpec, CarState, HALF_WIDTH, Hasher, LAP_LIMIT, OBSERVATION_SIZE, Projection,
    TICKS_PER_DECISION, Track, observe,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Driving,
    /// A corner left the track. The car stays where it is.
    Crashed,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub spec: CarSpec,
    pub state: CarState,
    pub status: Status,
    /// Metres driven along the centreline since the start. Driving backwards reduces it.
    pub distance: f64,
    /// Ticks taken by each finished lap.
    pub laps: Vec<u32>,
    position: Projection,
    requested: Action,
    action: Action,
}

impl Car {
    fn on_centreline(track: &Track, spec: CarSpec, point: usize, speed: f64) -> Self {
        let ([x, y], [tx, ty]) = (track.centre[point], track.tangent[point]);
        Self {
            spec,
            state: CarState {
                x,
                y,
                heading: libm::atan2(ty, tx),
                speed,
                ..CarState::default()
            },
            status: Status::Driving,
            distance: 0.0,
            laps: Vec::new(),
            position: track.project([x, y], point),
            requested: Action::default(),
            action: Action::default(),
        }
    }

    /// The action in effect since the last decision tick.
    pub fn action(&self) -> Action {
        self.action
    }

    fn step(&mut self, track: &Track) {
        self.state.step(&self.spec, self.action);

        let position = track.project([self.state.x, self.state.y], self.position.index);
        self.distance += track.progress(self.position, position);
        self.position = position;

        let corners = self.state.corners(&self.spec);
        let outside =
            |corner| libm::fabs(track.project(corner, position.index).lateral) > HALF_WIDTH;
        if corners.into_iter().any(outside) {
            self.status = Status::Crashed;
        }
    }
}

/// One track and the cars on it.
#[derive(Clone, Debug)]
pub struct World {
    /// Shared, because hundreds of worlds can use the same track.
    track: Arc<Track>,
    cars: Vec<Car>,
    tick: u32,
}

impl World {
    /// A single car standing on the start line.
    pub fn new(track: impl Into<Arc<Track>>, spec: CarSpec) -> Self {
        Self::rolling(track, spec, 0, 0.0)
    }

    /// A single car on the centreline at `point`, already moving at `speed`. Its laps
    /// count from there.
    pub fn rolling(track: impl Into<Arc<Track>>, spec: CarSpec, point: usize, speed: f64) -> Self {
        Self::with_cars(track.into(), spec, point, speed, 1)
    }

    /// `count` cars, all standing in the same place on the start line. They drive through
    /// each other.
    pub fn crowd(track: impl Into<Arc<Track>>, spec: CarSpec, count: usize) -> Self {
        Self::with_cars(track.into(), spec, 0, 0.0, count)
    }

    fn with_cars(track: Arc<Track>, spec: CarSpec, point: usize, speed: f64, count: usize) -> Self {
        let cars = vec![Car::on_centreline(&track, spec, point, speed); count];
        Self {
            track,
            cars,
            tick: 0,
        }
    }

    pub fn track(&self) -> &Track {
        &self.track
    }

    pub fn cars(&self) -> &[Car] {
        &self.cars
    }

    /// What the driver of `car` sees right now.
    pub fn observe(&self, car: usize) -> [f32; OBSERVATION_SIZE] {
        let car = &self.cars[car];
        observe(&self.track, &car.state, &car.spec)
    }

    /// Ticks since the start.
    pub fn now(&self) -> u32 {
        self.tick
    }

    /// Ticks since `car` last crossed the line.
    pub fn lap_ticks(&self, car: usize) -> u32 {
        self.tick - self.cars[car].laps.iter().sum::<u32>()
    }

    /// Whether the next tick starts a new decision.
    pub fn decides_next(&self) -> bool {
        self.tick.is_multiple_of(TICKS_PER_DECISION)
    }

    /// Sets what the driver of `car` wants. It takes effect at the next decision tick.
    pub fn set_action(&mut self, car: usize, action: Action) {
        self.cars[car].requested = action;
    }

    /// Advances every car by one physics step.
    pub fn tick(&mut self) {
        let decides = self.decides_next();
        self.tick += 1;
        for car in &mut self.cars {
            if decides {
                car.action = car.requested;
            }
            if car.status == Status::Crashed {
                continue;
            }
            car.step(&self.track);
            let line = self.track.length * (car.laps.len() + 1) as f64;
            if car.status == Status::Driving && car.distance >= line {
                car.laps.push(self.tick - car.laps.iter().sum::<u32>());
            }
        }
    }

    /// Equal hashes mean the cars are in bit-identical states. An action that waits for the
    /// next decision tick is input, not state, and is left out.
    pub fn hash(&self) -> u64 {
        let mut hash = Hasher::default();
        hash.u64(u64::from(self.tick));
        for car in &self.cars {
            let CarState {
                x,
                y,
                heading,
                speed,
                steer,
            } = car.state;
            for value in [x, y, heading, speed, steer, car.distance] {
                hash.f64(value);
            }
            hash.u64(u64::from(car.status == Status::Crashed));
            hash.f64(car.action.steer().into());
            hash.f64(car.action.pedal().into());
            hash.u64(car.laps.len() as u64);
            for &lap in &car.laps {
                hash.u64(lap.into());
            }
        }
        hash.finish()
    }
}

/// Drives one car from the start with recorded actions: steer and pedal for each decision.
/// Runs exactly `ticks` ticks; after the last recorded decision its action is kept.
pub fn replay(track: Track, spec: CarSpec, actions: &[f32], ticks: u32) -> World {
    let mut world = World::new(track, spec);
    let mut decisions = actions.as_chunks::<2>().0.iter();
    for _ in 0..ticks {
        if world.decides_next()
            && let Some(&[steer, pedal]) = decisions.next()
        {
            world.set_action(0, Action::new(steer, pedal));
        }
        world.tick();
    }
    world
}

/// Lets `driver` drive one lap from a standing start. Returns the ticks it took, or
/// `None` if the car left the track or was still driving after `LAP_LIMIT`.
pub fn drive_lap(
    track: Track,
    spec: CarSpec,
    mut driver: impl FnMut(&[f32; OBSERVATION_SIZE]) -> Action,
) -> Option<u32> {
    let mut world = World::new(track, spec);
    while world.now() < LAP_LIMIT && world.cars[0].status == Status::Driving {
        if world.decides_next() {
            let action = driver(&world.observe(0));
            world.set_action(0, action);
        }
        world.tick();
        if let Some(&lap) = world.cars[0].laps.first() {
            return Some(lap);
        }
    }
    None
}
