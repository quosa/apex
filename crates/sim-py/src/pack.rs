//! Packs of cars that race each other, for training and for judging.
use std::sync::Arc;

use apex_sim::{
    Action, CarSpec, OBSERVATION_SIZE, Policy, Race, Rng, Status, TICKS_PER_DECISION, Track, World,
};
use numpy::ndarray::Array2;
use numpy::{
    IntoPyArray, PyArray1, PyArray2, PyReadonlyArray1, PyReadonlyArray2, PyUntypedArrayMethods,
};
use pyo3::{exceptions::PyValueError, prelude::*};
use rayon::prelude::*;

use crate::gym::{generate, refuse_test_tracks};

const PACK: usize = 8;
/// Fastest start, m/s.
const MAX_START_SPEED: f64 = 15.0;
/// Metres along the road that are kept free around a car that starts.
const ROOM: f64 = 8.0;

struct Pack {
    world: World,
    rng: Rng,
    decisions: u32,
    /// Who drives each car: a rival, or `None` for the learner.
    drivers: [Option<usize>; PACK],
}

impl Pack {
    fn restart(&mut self, tracks: &[Arc<Track>], learners: usize, rivals: usize) {
        let mut pick = |count: usize| (self.rng.next_u64() % count as u64) as usize;
        let track = tracks[pick(tracks.len())].clone();
        self.drivers = std::array::from_fn(|car| (car >= learners).then(|| pick(rivals)));
        for car in (1..PACK).rev() {
            self.drivers.swap(car, pick(car + 1));
        }
        self.decisions = 0;
        let from_the_grid = pick(2) == 0;
        let mut place = self.rng.uniform(0.0, track.length);
        let speed = self.rng.uniform(0.0, MAX_START_SPEED);
        self.world = World::race(track, &vec![CarSpec::default(); PACK]);
        if from_the_grid {
            return;
        }
        for car in 0..PACK {
            let side = self.rng.uniform(-3.5, 3.5);
            self.world.place(car, place, side, speed);
            place -= self.rng.uniform(ROOM, 2.0 * ROOM);
        }
    }

    /// Brings a crashed car back, a little behind one of the others.
    fn return_car(&mut self, car: usize) {
        let length = self.world.track().length;
        for attempt in 0..20 {
            let other = &self.world.cars()[(self.rng.next_u64() % PACK as u64) as usize];
            let far = if attempt < 10 { 40.0 } else { 0.5 * length };
            let place = other.distance - self.rng.uniform(ROOM, far);
            let speed = other.state.speed.min(MAX_START_SPEED);
            let free = self.world.cars().iter().enumerate().all(|(i, there)| {
                let gap = (there.distance - place).rem_euclid(length);
                i == car || there.status == Status::Crashed || gap.min(length - gap) >= ROOM
            });
            if free {
                let side = self.rng.uniform(-3.5, 3.5);
                self.world.place(car, place, side, speed);
                return;
            }
        }
    }

    fn learners(&self) -> impl Iterator<Item = usize> + use<> {
        let drivers = self.drivers;
        (0..PACK).filter(move |&car| drivers[car].is_none())
    }
}

#[derive(Clone, Copy, Default)]
struct Outcome {
    progress: f32,
    crashed: bool,
    timed_out: bool,
    places: f32,
    bumps: f32,
}

/// Packs of 8 cars. Half of them start like a race, from the grid, the others somewhere on
/// the track and already moving. In each, `learners` cars are driven from Python, and have one row in
/// all arrays. Rivals, picked at random at every start, drive the others.
#[pyclass]
pub struct PackGym {
    tracks: Vec<Arc<Track>>,
    packs: Vec<Pack>,
    learners: usize,
    rivals: Vec<Policy>,
    limit: u32,
}

type StepArrays<'py> = (
    Bound<'py, PyArray1<f32>>,
    Bound<'py, PyArray1<bool>>,
    Bound<'py, PyArray1<bool>>,
    Bound<'py, PyArray1<f32>>,
    Bound<'py, PyArray1<f32>>,
);

#[pymethods]
impl PackGym {
    #[new]
    #[pyo3(signature = (seeds, packs, learners, rivals, seed, limit = 450))]
    fn new(
        seeds: Vec<Option<u32>>,
        packs: usize,
        learners: usize,
        rivals: Vec<Vec<f32>>,
        seed: u64,
        limit: u32,
    ) -> PyResult<Self> {
        refuse_test_tracks(&seeds)?;
        if seeds.is_empty() || packs == 0 || !(1..=PACK).contains(&learners) || rivals.is_empty() {
            return Err(PyValueError::new_err(
                "needs a track, a pack, 1 to 8 learners and a rival",
            ));
        }
        let tracks = generate(&seeds);
        let rivals = policies(rivals)?;
        let mut seeder = Rng::new(seed);
        let packs = (0..packs)
            .map(|_| {
                let mut pack = Pack {
                    world: World::new(tracks[0].clone(), CarSpec::default()),
                    rng: Rng::new(seeder.next_u64()),
                    decisions: 0,
                    drivers: [None; PACK],
                };
                pack.restart(&tracks, learners, rivals.len());
                // So that the packs do not all start again at the same moment.
                pack.decisions = (pack.rng.next_u64() % u64::from(limit)) as u32;
                pack
            })
            .collect();
        Ok(Self {
            tracks,
            packs,
            learners,
            rivals,
            limit,
        })
    }

    /// Adds a policy that rivals can drive with.
    fn add_rival(&mut self, policy: Vec<f32>) -> PyResult<()> {
        self.rivals.extend(policies(vec![policy])?);
        Ok(())
    }

    fn __len__(&self) -> usize {
        self.packs.len() * self.learners
    }

    fn observe<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<f32>> {
        let seen = py.detach(|| {
            let mut seen = Array2::zeros((self.packs.len() * self.learners, OBSERVATION_SIZE));
            seen.as_slice_mut()
                .expect("a new array is contiguous")
                .par_chunks_mut(OBSERVATION_SIZE * self.learners)
                .zip(&self.packs)
                .for_each(|(rows, pack)| {
                    for (row, car) in rows.chunks_mut(OBSERVATION_SIZE).zip(pack.learners()) {
                        row.copy_from_slice(&pack.world.observe(car));
                    }
                });
            seen
        });
        seen.into_pyarray(py)
    }

    /// Lets every car act once. Returns, for each learner: metres of progress, crashed,
    /// timed out, places won (or lost, if negative), and bumps it was to blame for.
    fn step<'py>(
        &mut self,
        py: Python<'py>,
        actions: PyReadonlyArray2<'py, f32>,
    ) -> PyResult<StepArrays<'py>> {
        let rows = self.packs.len() * self.learners;
        if actions.shape() != [rows, 2] {
            let text = format!("actions must have shape ({rows}, 2)");
            return Err(PyValueError::new_err(text));
        }
        let actions = actions.as_array();
        let (learners, limit, rivals) = (self.learners, self.limit, &self.rivals);
        let mut outcomes = vec![Outcome::default(); rows];
        py.detach(|| {
            let packs = self.packs.par_iter_mut().enumerate();
            packs
                .zip(outcomes.par_chunks_mut(learners))
                .for_each(|((i, pack), outcomes)| {
                    let mut row = i * learners;
                    for car in 0..PACK {
                        let action = if let Some(rival) = pack.drivers[car] {
                            rivals[rival].act(&pack.world.observe(car))
                        } else {
                            row += 1;
                            Action::new(actions[[row - 1, 0]], actions[[row - 1, 1]])
                        };
                        pack.world.set_action(car, action);
                    }
                    advance(pack, outcomes, limit);
                });
        });
        let numbers = |value: fn(&Outcome) -> f32| {
            let column: Vec<f32> = outcomes.iter().map(value).collect();
            column.into_pyarray(py)
        };
        let flags = |value: fn(&Outcome) -> bool| {
            let column: Vec<bool> = outcomes.iter().map(value).collect();
            column.into_pyarray(py)
        };
        Ok((
            numbers(|o| o.progress),
            flags(|o| o.crashed),
            flags(|o| o.timed_out),
            numbers(|o| o.places),
            numbers(|o| o.bumps),
        ))
    }

    /// Brings back the crashed cars where `which` is true, and starts packs whose time is
    /// up again somewhere else.
    fn reset(&mut self, py: Python<'_>, which: PyReadonlyArray1<'_, bool>) -> PyResult<()> {
        let rows = self.packs.len() * self.learners;
        if which.len() != rows {
            let text = format!("which must have length {rows}");
            return Err(PyValueError::new_err(text));
        }
        let which = which.as_array();
        let (tracks, learners, limit) = (&self.tracks, self.learners, self.limit);
        let rivals = self.rivals.len();
        py.detach(|| {
            self.packs.par_iter_mut().enumerate().for_each(|(i, pack)| {
                if pack.decisions >= limit {
                    pack.restart(tracks, learners, rivals);
                    return;
                }
                for (k, car) in pack.learners().enumerate() {
                    if which[i * learners + k] {
                        pack.return_car(car);
                    }
                }
            });
        });
        Ok(())
    }
}

fn advance(pack: &mut Pack, outcomes: &mut [Outcome], limit: u32) {
    let before: Vec<_> = pack
        .world
        .cars()
        .iter()
        .map(|c| (c.distance, c.caused))
        .collect();
    for _ in 0..TICKS_PER_DECISION {
        pack.world.tick();
    }
    pack.decisions += 1;
    let time_is_up = pack.decisions >= limit;
    let cars = pack.world.cars();
    let driving = |car: usize| cars[car].status == Status::Driving;
    for (outcome, car) in outcomes.iter_mut().zip(pack.learners()) {
        let place = |distance: &dyn Fn(usize) -> f64| {
            let behind = |&other: &usize| driving(other) && distance(other) < distance(car);
            (0..PACK).filter(behind).count() as f32
        };
        *outcome = Outcome {
            progress: (cars[car].distance - before[car].0) as f32,
            crashed: !driving(car),
            timed_out: driving(car) && time_is_up,
            places: if driving(car) {
                place(&|i| cars[i].distance) - place(&|i| before[i].0)
            } else {
                0.0
            },
            bumps: (cars[car].caused - before[car].1) as f32,
        };
    }
    for car in 0..PACK {
        if pack.drivers[car].is_some() && pack.world.cars()[car].status == Status::Crashed {
            pack.return_car(car);
        }
    }
}

fn policies(numbers: Vec<Vec<f32>>) -> PyResult<Vec<Policy>> {
    let policy = |numbers| Policy::new(numbers);
    let all: Option<Vec<_>> = numbers.into_iter().map(policy).collect();
    all.ok_or_else(|| PyValueError::new_err("not a valid policy"))
}

/// Per race and car: the place from 0 for the winner, the tick it finished or 0, whether
/// it crashed, and the bumps it caused.
type RaceArrays<'py> = (
    Bound<'py, PyArray2<u32>>,
    Bound<'py, PyArray2<u32>>,
    Bound<'py, PyArray2<bool>>,
    Bound<'py, PyArray2<u32>>,
);

/// Drives whole races from the grid. `grids` has a row per race: which of `drivers` starts
/// in each place, from the front.
#[pyfunction]
pub fn drive_races<'py>(
    py: Python<'py>,
    seeds: Vec<Option<u32>>,
    grids: Vec<Vec<usize>>,
    drivers: Vec<Vec<f32>>,
    laps: usize,
) -> PyResult<RaceArrays<'py>> {
    let drivers: Vec<Arc<Policy>> = policies(drivers)?.into_iter().map(Arc::new).collect();
    let cars = grids.first().map_or(0, Vec::len);
    let valid = |grid: &Vec<usize>| grid.len() == cars && grid.iter().all(|&d| d < drivers.len());
    if seeds.len() != grids.len() || cars == 0 || !grids.iter().all(valid) {
        return Err(PyValueError::new_err("needs one full grid per track"));
    }
    let races: Vec<Race> = py.detach(|| {
        let tracks = generate(&seeds);
        let start = |(track, grid): (Arc<Track>, &Vec<usize>)| {
            let grid = grid.iter().map(|&d| drivers[d].clone()).collect();
            let mut race = Race::new(track, grid, laps);
            while !race.over() {
                race.tick();
            }
            race
        };
        tracks.into_par_iter().zip(&grids).map(start).collect()
    });
    let mut places = Array2::zeros((races.len(), cars));
    for (i, race) in races.iter().enumerate() {
        for (place, car) in race.order().into_iter().enumerate() {
            places[[i, car]] = place as u32;
        }
    }
    let size = (races.len(), cars);
    let ticks = Array2::from_shape_fn(size, |(i, car)| races[i].finished()[car].unwrap_or(0));
    let crashed = Array2::from_shape_fn(size, |(i, car)| {
        races[i].finished()[car].is_none() && races[i].world().cars()[car].status == Status::Crashed
    });
    let caused = Array2::from_shape_fn(size, |(i, car)| races[i].world().cars()[car].caused);
    Ok((
        places.into_pyarray(py),
        ticks.into_pyarray(py),
        crashed.into_pyarray(py),
        caused.into_pyarray(py),
    ))
}
