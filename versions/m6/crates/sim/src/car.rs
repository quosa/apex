use crate::DT;

/// What a car can do. Each car has its own, so they can differ in a race.
#[derive(Clone, Debug, PartialEq)]
pub struct CarSpec {
    pub length: f64,
    pub width: f64,
    pub wheelbase: f64,
    /// m/s² at full throttle.
    pub acceleration: f64,
    /// m/s² at full brake.
    pub braking: f64,
    /// Deceleration per (m/s)². Together with `acceleration` it sets the top speed.
    pub drag: f64,
    /// Largest sideways acceleration, m/s².
    pub grip: f64,
    /// Largest steering angle, radians.
    pub max_steer: f64,
    /// How fast the steering angle can change, radians per second.
    pub steer_rate: f64,
}

impl Default for CarSpec {
    fn default() -> Self {
        Self {
            length: 4.5,
            width: 2.0,
            wheelbase: 2.6,
            acceleration: 8.0,
            braking: 14.0,
            drag: 0.0032,
            grip: 14.0,
            max_steer: 0.5,
            steer_rate: 3.0,
        }
    }
}

/// What a driver asks for. Both values are always within -1..=1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Action {
    steer: f32,
    pedal: f32,
}

impl Action {
    /// `steer`: full right (-1) to full left (1). `pedal`: full brake (-1) to full throttle (1).
    pub fn new(steer: f32, pedal: f32) -> Self {
        let limit = |value: f32| {
            if value.is_nan() {
                0.0
            } else {
                value.clamp(-1.0, 1.0)
            }
        };
        Self {
            steer: limit(steer),
            pedal: limit(pedal),
        }
    }

    pub fn steer(self) -> f32 {
        self.steer
    }

    pub fn pedal(self) -> f32 {
        self.pedal
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarState {
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub speed: f64,
    /// Current steering angle, radians.
    pub steer: f64,
}

impl CarState {
    /// Advances one tick: a bicycle model whose turn rate is capped by grip.
    /// Above the cap the car runs wide.
    pub(crate) fn step(&mut self, spec: &CarSpec, action: Action) {
        let steer_change = f64::from(action.steer) * spec.max_steer - self.steer;
        let most = spec.steer_rate * DT;
        self.steer += steer_change.clamp(-most, most);

        let pedal = f64::from(action.pedal);
        let force = if pedal > 0.0 {
            spec.acceleration
        } else {
            spec.braking
        };
        let acceleration = force * pedal - spec.drag * self.speed * self.speed;
        self.speed = (self.speed + acceleration * DT).max(0.0);

        let turn = self.speed * libm::tan(self.steer) / spec.wheelbase;
        let cap = spec.grip / self.speed.max(0.1);
        self.heading += turn.clamp(-cap, cap) * DT;
        self.x += self.speed * libm::cos(self.heading) * DT;
        self.y += self.speed * libm::sin(self.heading) * DT;
    }

    /// Share of the available grip the current steering asks for. 1 means the car runs wide.
    pub fn grip_used(&self, spec: &CarSpec) -> f64 {
        let sideways = self.speed * self.speed * libm::fabs(libm::tan(self.steer)) / spec.wheelbase;
        (sideways / spec.grip).min(1.0)
    }

    pub fn corners(&self, spec: &CarSpec) -> [[f64; 2]; 4] {
        let (sin, cos) = (libm::sin(self.heading), libm::cos(self.heading));
        [(0.5, 0.5), (0.5, -0.5), (-0.5, 0.5), (-0.5, -0.5)].map(|(along, across)| {
            let (l, w) = (along * spec.length, across * spec.width);
            [self.x + l * cos - w * sin, self.y + l * sin + w * cos]
        })
    }
}
