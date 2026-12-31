use alloc::{sync::Arc, vec, vec::Vec};

use crate::{
    Action, CarSpec, CarState, HALF_WIDTH, Hasher, LAP_LIMIT, OBSERVATION_SIZE, Projection,
    TICKS_PER_DECISION, TICKS_PER_SECOND, Track, contact::collide, observe,
};

/// Cars that touch again within this time are still in the same bump.
const SAME_BUMP: u32 = TICKS_PER_SECOND / 2;
/// Metres per second. Cars that touch more gently than this just rub.
const RUB: f64 = 0.5;
/// Metres between two rows of the starting grid, and from the centreline to each column.
const GRID_ROW: f64 = 8.0;
const GRID_SIDE: f64 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Driving,
    /// A corner left the track. The car stays where it is, and out of the way: the others
    /// neither see it nor hit it.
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
    /// Bumps this car was to blame for, and those it was not.
    pub caused: u32,
    pub suffered: u32,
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
            caused: 0,
            suffered: 0,
            position: track.project([x, y], point),
            requested: Action::default(),
            action: Action::default(),
        }
    }

    /// The action in effect since the last decision tick.
    pub fn action(&self) -> Action {
        self.action
    }

    /// Finds out where the car is on the track after it moved.
    fn follow(&mut self, track: &Track) {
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
    /// When each pair of cars last touched. `None` if cars drive through each other.
    touched: Option<Vec<Option<u32>>>,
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
            touched: None,
        }
    }

    /// A race: one car for each of `specs`, on a starting grid behind the line, two by two.
    /// The first is in front. These cars see and touch each other.
    pub fn race(track: impl Into<Arc<Track>>, specs: &[CarSpec]) -> Self {
        let mut world = Self::with_cars(track.into(), CarSpec::default(), 0, 0.0, specs.len());
        world.touched = Some(vec![None; specs.len() * specs.len()]);
        for (i, spec) in specs.iter().enumerate() {
            world.cars[i].spec = spec.clone();
            let side = if i % 2 == 0 { GRID_SIDE } else { -GRID_SIDE };
            world.place(i, -(GRID_ROW * i as f64), side, 0.0);
        }
        world
    }

    /// Puts a car on the road at `distance` metres from the start and `side` metres left of
    /// the centreline, as if it had driven there. It has no laps yet.
    pub fn place(&mut self, car: usize, distance: f64, side: f64, speed: f64) {
        let track = &self.track;
        let points = libm::round(distance / track.spacing());
        let point = (points as i64).rem_euclid(track.centre.len() as i64) as usize;
        let [tx, ty] = track.tangent[point];
        let mut placed = Car::on_centreline(track, self.cars[car].spec.clone(), point, speed);
        placed.state.x -= side * ty;
        placed.state.y += side * tx;
        placed.position = track.project([placed.state.x, placed.state.y], point);
        placed.distance = points * track.spacing();
        self.cars[car] = placed;
        let count = self.cars.len();
        for other in 0..count {
            if let Some(touched) = &mut self.touched {
                touched[car * count + other] = None;
                touched[other * count + car] = None;
            }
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
        let me = &self.cars[car];
        let others = self.cars.iter().enumerate().filter(|&(i, other)| {
            self.touched.is_some() && i != car && other.status == Status::Driving
        });
        let others = others.map(|(_, other)| (&other.state, &other.spec));
        observe(&self.track, &me.state, &me.spec, others)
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
            if car.status == Status::Driving {
                car.state.step(&car.spec, car.action);
            }
        }
        self.collide();
        for car in &mut self.cars {
            if car.status == Status::Crashed {
                continue;
            }
            car.follow(&self.track);
            let line = self.track.length * (car.laps.len() + 1) as f64;
            if car.status == Status::Driving && car.distance >= line {
                car.laps.push(self.tick - car.laps.iter().sum::<u32>());
            }
        }
    }

    fn collide(&mut self) {
        let Some(touched) = &mut self.touched else {
            return;
        };
        let count = self.cars.len();
        for second in 1..count {
            let (before, rest) = self.cars.split_at_mut(second);
            let b = &mut rest[0];
            for (first, a) in before.iter_mut().enumerate() {
                if a.status == Status::Crashed || b.status == Status::Crashed {
                    continue;
                }
                let Some(hit) = collide(&mut a.state, &a.spec, &mut b.state, &b.spec) else {
                    continue;
                };
                if hit.speed < RUB {
                    continue;
                }
                let last = touched[first * count + second].replace(self.tick);
                if last.is_some_and(|last| self.tick - last <= SAME_BUMP) {
                    continue;
                }
                let (guilty, victim) = if hit.first_to_blame {
                    (&mut *a, &mut *b)
                } else {
                    (&mut *b, &mut *a)
                };
                guilty.caused += 1;
                victim.suffered += 1;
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
