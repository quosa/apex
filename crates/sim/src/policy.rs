//! A learned driver: a small neural network, trained in `train/`.
use alloc::vec::Vec;

use crate::{Action, OBSERVATION_SIZE, Rng, SOLO_SIZE};

const HIDDEN: usize = 64;
const ACTIONS: usize = 2;

const fn layer_size(inputs: usize, outputs: usize) -> usize {
    (inputs + 1) * outputs
}

const fn policy_size(inputs: usize) -> usize {
    layer_size(inputs, HIDDEN) + layer_size(HIDDEN, HIDDEN) + layer_size(HIDDEN, ACTIONS) + ACTIONS
}

/// Numbers in a policy: the three layers, then how much each action varies.
pub const POLICY_SIZE: usize = policy_size(OBSERVATION_SIZE);
/// The same for a driver that only sees the road.
pub const SOLO_POLICY_SIZE: usize = policy_size(SOLO_SIZE);

/// Two hidden layers of 64 with tanh. Turns an observation into steer and pedal.
///
/// The numbers are one flat list. Each layer has its weights, one row per output, and
/// then its biases. The last two are the logarithms of the standard deviations.
#[derive(Clone, Debug)]
pub struct Policy {
    numbers: Vec<f32>,
    /// It reads this many numbers of the observation, from the front.
    inputs: usize,
}

impl Policy {
    /// `None` if there are too many or too few numbers, or one is not finite.
    pub fn new(numbers: Vec<f32>) -> Option<Self> {
        let inputs = match numbers.len() {
            POLICY_SIZE => OBSERVATION_SIZE,
            SOLO_POLICY_SIZE => SOLO_SIZE,
            _ => return None,
        };
        let valid = numbers.iter().all(|n| n.is_finite());
        valid.then_some(Self { numbers, inputs })
    }

    /// What the network answers, before it is limited to what a car can do.
    pub fn mean(&self, seen: &[f32; OBSERVATION_SIZE]) -> [f32; ACTIONS] {
        let (first, rest) = self.numbers.split_at(layer_size(self.inputs, HIDDEN));
        let (second, rest) = rest.split_at(layer_size(HIDDEN, HIDDEN));
        let hidden: [f32; HIDDEN] = layer(first, &seen[..self.inputs]).map(libm::tanhf);
        let hidden: [f32; HIDDEN] = layer(second, &hidden).map(libm::tanhf);
        layer(rest, &hidden)
    }

    /// The driver at its best: no variation.
    pub fn act(&self, seen: &[f32; OBSERVATION_SIZE]) -> Action {
        let [steer, pedal] = self.mean(seen);
        Action::new(steer, pedal)
    }

    /// The driver as it trains: it varies what it does, to find out what works better.
    pub fn explore(&self, seen: &[f32; OBSERVATION_SIZE], rng: &mut Rng) -> Action {
        let [steer, pedal] = self.mean(seen);
        let spread = &self.numbers[self.numbers.len() - ACTIONS..];
        let mut vary = |mean: f32, spread: f32| mean + libm::expf(spread) * rng.normal() as f32;
        Action::new(vary(steer, spread[0]), vary(pedal, spread[1]))
    }
}

fn layer<const OUT: usize>(numbers: &[f32], input: &[f32]) -> [f32; OUT] {
    let inputs = input.len();
    let (weights, biases) = numbers.split_at(inputs * OUT);
    core::array::from_fn(|out| {
        let row = &weights[out * inputs..(out + 1) * inputs];
        let sum: f32 = row.iter().zip(input).map(|(w, x)| w * x).sum();
        sum + biases[out]
    })
}
