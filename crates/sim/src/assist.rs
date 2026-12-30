use crate::CarSpec;

/// Full stick asks for this much more than the grip limit, so a player can still
/// push too hard and run wide.
const MARGIN: f64 = 1.3;

/// Turns a player's stick (-1 left, 1 right) into a steering action.
///
/// At 50 m/s the tyres saturate below 1° of steering. The stick is therefore scaled
/// to the angle that is useful at the current speed. This happens before the action
/// is recorded, so replays do not depend on it.
pub fn steer_for_stick(stick: f32, speed: f64, spec: &CarSpec) -> f32 {
    let limit = libm::atan(MARGIN * spec.grip * spec.wheelbase / (speed * speed).max(1.0));
    -stick * (limit / spec.max_steer).min(1.0) as f32
}
