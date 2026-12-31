//! Many independent cars, stepped in parallel with one call from Python.
use std::sync::Arc;

use apex_sim::{
    Action, CarSpec, OBSERVATION_SIZE, Policy, Rng, Status, TICKS_PER_DECISION, TRACK_POINTS,
    Track, World, rule_based,
};
use numpy::ndarray::Array2;
use numpy::{
    IntoPyArray, PyArray1, PyArray2, PyReadonlyArray1, PyReadonlyArray2, PyUntypedArrayMethods,
};
use pyo3::{exceptions::PyValueError, prelude::*};
use rayon::prelude::*;

/// The tracks in eval/test_tracks.json, which judge drivers and must not train them.
const TEST_SEEDS: std::ops::RangeInclusive<u32> = 1_000_000..=1_000_099;
/// Fastest rolling start in training, m/s.
const MAX_START_SPEED: f64 = 15.0;
/// Cars handled by one thread at a time.
const CHUNK: usize = 16;

struct Slot {
    world: World,
    rng: Rng,
    decisions: u32,
}

/// What happened to one car in one decision.
#[derive(Clone, Copy)]
struct Outcome {
    progress: f32,
    crashed: bool,
    timed_out: bool,
}

/// A batch of cars, each alone on its track. All arrays have one row per car. A track is
/// its seed, or `None` for the hand-drawn circuit.
///
/// `Gym(seeds, cars, seed)` is for training: every reset picks a random track from
/// `seeds`, a random place on it and a random speed. The same arguments and actions
/// always give the same results, whatever the number of threads.
/// `Gym.lineup(seeds)` is for scoring: one car per track, standing on the start line.
#[pyclass]
pub struct Gym {
    tracks: Vec<Arc<Track>>,
    slots: Vec<Slot>,
    /// Decisions until an attempt times out.
    limit: u32,
    lineup: bool,
}

impl Gym {
    fn restart(tracks: &[Arc<Track>], slot: &mut Slot) {
        let mut pick = |count: usize| (slot.rng.next_u64() % count as u64) as usize;
        let (track, point) = (pick(tracks.len()), pick(TRACK_POINTS));
        let speed = slot.rng.uniform(0.0, MAX_START_SPEED);
        slot.world = World::rolling(tracks[track].clone(), CarSpec::default(), point, speed);
        slot.decisions = 0;
    }

    fn per_car<'py, T: numpy::Element + Send>(
        &self,
        py: Python<'py>,
        value: impl Fn(&World) -> T,
    ) -> Bound<'py, PyArray1<T>> {
        let values: Vec<T> = self.slots.iter().map(|slot| value(&slot.world)).collect();
        values.into_pyarray(py)
    }
}

type StepArrays<'py> = (
    Bound<'py, PyArray1<f32>>,
    Bound<'py, PyArray1<bool>>,
    Bound<'py, PyArray1<bool>>,
);

#[pymethods]
impl Gym {
    #[new]
    #[pyo3(signature = (seeds, cars, seed, limit = 900))]
    fn new(
        py: Python<'_>,
        seeds: Vec<Option<u32>>,
        cars: usize,
        seed: u64,
        limit: u32,
    ) -> PyResult<Self> {
        if seeds.is_empty() || cars == 0 {
            return Err(PyValueError::new_err(
                "needs at least one track and one car",
            ));
        }
        refuse_test_tracks(&seeds)?;
        Ok(py.detach(|| {
            let tracks = generate(&seeds);
            let mut seeder = Rng::new(seed);
            let slots = (0..cars)
                .map(|_| {
                    let mut slot = Slot {
                        world: World::new(tracks[0].clone(), CarSpec::default()),
                        rng: Rng::new(seeder.next_u64()),
                        decisions: 0,
                    };
                    Self::restart(&tracks, &mut slot);
                    slot
                })
                .collect();
            Self {
                tracks,
                slots,
                limit,
                lineup: false,
            }
        }))
    }

    /// One car per track, standing on the start line. It cannot be reset.
    #[staticmethod]
    fn lineup(py: Python<'_>, seeds: Vec<Option<u32>>) -> Self {
        py.detach(|| {
            let tracks = generate(&seeds);
            let slots = tracks
                .iter()
                .map(|track| Slot {
                    world: World::new(track.clone(), CarSpec::default()),
                    rng: Rng::new(0),
                    decisions: 0,
                })
                .collect();
            Self {
                tracks,
                slots,
                limit: u32::MAX,
                lineup: true,
            }
        })
    }

    fn __len__(&self) -> usize {
        self.slots.len()
    }

    /// What each car sees: float32, one row of 42 numbers per car.
    fn observe<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<f32>> {
        let seen = py.detach(|| {
            let mut seen = Array2::zeros((self.slots.len(), OBSERVATION_SIZE));
            seen.as_slice_mut()
                .expect("a new array is contiguous")
                .par_chunks_mut(OBSERVATION_SIZE)
                .zip(&self.slots)
                .with_min_len(CHUNK)
                .for_each(|(row, slot)| row.copy_from_slice(&slot.world.observe(0)));
            seen
        });
        seen.into_pyarray(py)
    }

    /// Lets every car act once. `actions` is float32, one row of steer and pedal per car.
    ///
    /// Returns three arrays: metres of progress, crashed, and timed out. A car is never
    /// both crashed and timed out. Nothing is reset, so the last observation of an attempt
    /// can still be read; call `reset` with `crashed | timed_out` before the next step.
    fn step<'py>(
        &mut self,
        py: Python<'py>,
        actions: PyReadonlyArray2<'py, f32>,
    ) -> PyResult<StepArrays<'py>> {
        if actions.shape() != [self.slots.len(), 2] {
            let text = format!("actions must have shape ({}, 2)", self.slots.len());
            return Err(PyValueError::new_err(text));
        }
        let actions = actions.as_array();
        let limit = self.limit;
        let outcomes: Vec<Outcome> = py.detach(|| {
            self.slots
                .par_iter_mut()
                .enumerate()
                .with_min_len(CHUNK)
                .map(|(i, slot)| {
                    let before = slot.world.cars()[0].distance;
                    slot.world
                        .set_action(0, Action::new(actions[[i, 0]], actions[[i, 1]]));
                    for _ in 0..TICKS_PER_DECISION {
                        slot.world.tick();
                    }
                    slot.decisions += 1;
                    let car = &slot.world.cars()[0];
                    let crashed = car.status == Status::Crashed;
                    Outcome {
                        progress: (car.distance - before) as f32,
                        crashed,
                        timed_out: !crashed && slot.decisions >= limit,
                    }
                })
                .collect()
        });
        let column = |value: fn(&Outcome) -> bool| {
            outcomes
                .iter()
                .map(value)
                .collect::<Vec<_>>()
                .into_pyarray(py)
        };
        let progress: Vec<f32> = outcomes.iter().map(|o| o.progress).collect();
        Ok((
            progress.into_pyarray(py),
            column(|o| o.crashed),
            column(|o| o.timed_out),
        ))
    }

    /// Starts a new attempt for every car where `which` is true.
    fn reset(&mut self, py: Python<'_>, which: PyReadonlyArray1<'_, bool>) -> PyResult<()> {
        if self.lineup {
            return Err(PyValueError::new_err("a lineup cannot be reset"));
        }
        if which.len() != self.slots.len() {
            let text = format!("which must have length {}", self.slots.len());
            return Err(PyValueError::new_err(text));
        }
        let which = which.as_array();
        let tracks = &self.tracks;
        py.detach(|| {
            for (slot, _) in self
                .slots
                .iter_mut()
                .zip(which)
                .filter(|(_, reset)| **reset)
            {
                Self::restart(tracks, slot);
            }
        });
        Ok(())
    }

    /// Ticks of each car's first lap in this attempt, or 0 if it has not finished one.
    fn first_laps<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u32>> {
        self.per_car(py, |world| {
            world.cars()[0].laps.first().copied().unwrap_or(0)
        })
    }

    /// Laps driven in this attempt, as a fraction: 0.5 is half way round.
    fn laps_driven<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        self.per_car(py, |world| world.cars()[0].distance / world.track().length)
    }
}

pub fn refuse_test_tracks(seeds: &[Option<u32>]) -> PyResult<()> {
    let mut numbers = seeds.iter().flatten();
    if let Some(test) = numbers.find(|seed| TEST_SEEDS.contains(seed)) {
        let text = format!("track {test} is a test track; never train on it");
        return Err(PyValueError::new_err(text));
    }
    Ok(())
}

pub fn generate(seeds: &[Option<u32>]) -> Vec<Arc<Track>> {
    let track = |seed: &Option<u32>| Arc::new(seed.map_or_else(Track::circuit, Track::generate));
    seeds.par_iter().map(track).collect()
}

/// The action the rule-based driver takes for each observation.
#[pyfunction]
#[pyo3(name = "rule_based")]
pub fn rule_based_batch<'py>(
    py: Python<'py>,
    seen: PyReadonlyArray2<'py, f32>,
) -> PyResult<Bound<'py, PyArray2<f32>>> {
    if seen.shape()[1] != OBSERVATION_SIZE {
        let text = format!("observations must have {OBSERVATION_SIZE} columns");
        return Err(PyValueError::new_err(text));
    }
    let seen = seen.as_array();
    let mut actions = Array2::zeros((seen.nrows(), 2));
    for (row, mut action) in seen.rows().into_iter().zip(actions.rows_mut()) {
        let chosen = rule_based(&std::array::from_fn(|i| row[i]));
        action[0] = chosen.steer();
        action[1] = chosen.pedal();
    }
    Ok(actions.into_pyarray(py))
}

/// What a policy answers in Rust, for comparison with PyTorch.
#[pyfunction]
pub fn policy_mean<'py>(
    py: Python<'py>,
    numbers: Vec<f32>,
    seen: PyReadonlyArray2<'py, f32>,
) -> PyResult<Bound<'py, PyArray2<f32>>> {
    let policy = Policy::new(numbers).ok_or_else(|| PyValueError::new_err("not a valid policy"))?;
    if seen.shape()[1] != OBSERVATION_SIZE {
        let text = format!("observations must have {OBSERVATION_SIZE} columns");
        return Err(PyValueError::new_err(text));
    }
    let seen = seen.as_array();
    let answers = py.detach(|| {
        let mut answers = Array2::zeros((seen.nrows(), 2));
        answers
            .as_slice_mut()
            .expect("a new array is contiguous")
            .par_chunks_mut(2)
            .enumerate()
            .with_min_len(CHUNK)
            .for_each(|(car, answer)| {
                answer.copy_from_slice(&policy.mean(&std::array::from_fn(|i| seen[[car, i]])));
            });
        answers
    });
    Ok(answers.into_pyarray(py))
}
