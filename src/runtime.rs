//! Dependency-free deterministic vehicle simulation and six-part render transforms.
//! Axes: +X forward, +Y up, +Z left. Physics runs at the server's 20 TPS cadence.
use core::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl V3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub fn len(self) -> f32 { (self.x * self.x + self.y * self.y + self.z * self.z).sqrt() }
}
impl Add for V3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self { Self { x: self.x + rhs.x, y: self.y + rhs.y, z: self.z + rhs.z } }
}
impl AddAssign for V3 { fn add_assign(&mut self, rhs: Self) { *self = *self + rhs; } }
impl Sub for V3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self { Self { x: self.x - rhs.x, y: self.y - rhs.y, z: self.z - rhs.z } }
}
impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, scale: f32) -> Self { Self { x: self.x * scale, y: self.y * scale, z: self.z * scale } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Q { pub x: f32, pub y: f32, pub z: f32, pub w: f32 }
impl Q {
    pub const ID: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    pub fn axis(axis: V3, angle: f32) -> Self {
        let half = angle * 0.5;
        let sin = half.sin();
        Self { x: axis.x * sin, y: axis.y * sin, z: axis.z * sin, w: half.cos() }
    }
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
        }
    }
    pub fn rotate(self, vector: V3) -> V3 {
        let qv = V3 { x: self.x, y: self.y, z: self.z };
        let t = cross(qv, vector) * 2.0;
        vector + t * self.w + cross(qv, t)
    }
}
fn cross(a: V3, b: V3) -> V3 {
    V3 { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x }
}

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub offsets: [V3; 6],
    pub driver_seat: V3,
    pub wheel_radius: f32,
    pub wheelbase: f32,
    pub track: f32,
}
impl Rig {
    /// Parses the committed rig once; no parsing or allocation is done per tick.
    pub fn from_json(source: &str) -> Option<Self> {
        let mut offsets = [V3::ZERO; 6];
        let mut rest = source;
        for slot in &mut offsets { *slot = json_vec3(&mut rest, "\"offset\"")?; }
        let mut seat_source = source;
        Some(Self {
            offsets,
            driver_seat: json_vec3(&mut seat_source, "\"driver_seat\"")?,
            wheel_radius: json_number(source, "wheel_radius")?,
            wheelbase: json_number(source, "wheelbase")?,
            track: json_number(source, "track")?,
        })
    }
}
fn json_vec3(rest: &mut &str, key: &str) -> Option<V3> {
    let at = rest.find(key)? + key.len();
    *rest = &rest[at..];
    let open = rest.find('[')? + 1;
    *rest = &rest[open..];
    let mut values = [0.0; 3];
    for value in &mut values {
        let start = rest.find(|ch: char| ch.is_ascii_digit() || matches!(ch, '-' | '+'))?;
        *rest = &rest[start..];
        let end = rest.find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(rest.len());
        *value = rest[..end].parse().ok()?;
        *rest = &rest[end..];
    }
    Some(V3 { x: values[0], y: values[1], z: values[2] })
}
fn json_number(source: &str, key: &str) -> Option<f32> {
    let at = source.find(key)? + key.len();
    let rest = &source[at..];
    let start = rest.find(|ch: char| ch.is_ascii_digit() || matches!(ch, '-' | '+'))?;
    let rest = &rest[start..];
    let end = rest.find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f32,
    pub steer: f32,
    pub brake: bool,
    pub drift: bool,
    pub boost: bool,
    pub lower: bool,
}
impl Controls {
    /// W/S throttle and reverse; A/D steering; Space handbrake/drift; Shift dismount/lower.
    pub fn from_keys(w: bool, a: bool, s: bool, d: bool, space: bool, shift: bool) -> Self {
        Self {
            throttle: (w as i8 - s as i8) as f32,
            steer: (a as i8 - d as i8) as f32,
            brake: false,
            drift: space,
            boost: false,
            lower: shift,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub grip: f32,
    pub rolling_drag: f32,
    /// Highest supporting collision top below the wheel footprint, if sampled.
    pub ground_y: Option<f32>,
    /// Terrain plane attitude in radians, measured across the wheelbase and track.
    pub pitch: f32,
    pub roll: f32,
}
impl Default for Surface {
    fn default() -> Self { Self { grip: 1.0, rolling_drag: 0.018, ground_y: None, pitch: 0.0, roll: 0.0 } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform { pub position: V3, pub rotation: Q }
#[derive(Clone, Copy, Debug, Default)]
pub struct TickResult { pub dirty: bool, pub fine_detail: bool, pub transforms: [Transform; 6] }

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub position: V3,
    pub yaw: f32,
    pub speed: f32,
    pub lateral_speed: f32,
    pub vertical_speed: f32,
    pub wheel_spin: f32,
    pub steer: f32,
    pub pitch: f32,
    pub roll: f32,
    pub boost_charge: f32,
    pub boost_timer: f32,
    pub lowered: f32,
    pub drifting: bool,
    pub(crate) last: [Transform; 6],
    pub(crate) has_last: bool,
}
impl Default for Vehicle {
    fn default() -> Self {
        Self {
            position: V3::ZERO, yaw: 0.0, speed: 0.0, lateral_speed: 0.0, vertical_speed: 0.0,
            wheel_spin: 0.0, steer: 0.0, pitch: 0.0, roll: 0.0, boost_charge: 0.0,
            boost_timer: 0.0, lowered: 0.0, drifting: false, last: [Transform::default(); 6], has_last: false,
        }
    }
}
impl Vehicle {
    /// Fixed-size, allocation-free 20-TPS step. `dt` is seconds (normally 0.05).
    pub fn tick(&mut self, controls: Controls, surface: Surface, rig: &Rig, dt: f32, nearest_player: f32) -> TickResult {
        let dt = dt.clamp(0.0, 0.1);
        let grip = surface.grip.clamp(0.08, 1.5);
        let throttle = controls.throttle.clamp(-1.0, 1.0);
        let steer = controls.steer.clamp(-1.0, 1.0);
        let old_speed = self.speed;
        let top_forward = 88.0; // 317 km/h, close to a tuned high-performance coupe.
        let top_reverse = 20.0;
        let opposing = throttle * self.speed < 0.0;
        if controls.brake || (opposing && self.speed.abs() > 0.35) {
            // Strong but progressive service braking; reverse torque engages after braking.
            let brake_rate = if controls.drift { 10.5 } else { 7.8 };
            self.speed = approach_zero(self.speed, brake_rate * dt);
        } else if throttle != 0.0 {
            let speed_fraction = (self.speed.abs() / top_forward).clamp(0.0, 1.0);
            let engine_curve = 1.0 - 0.42 * speed_fraction * speed_fraction;
            let mini_turbo = if self.boost_timer > 0.0 { 1.55 } else { 1.0 };
            self.speed += throttle * 13.0 * engine_curve * mini_turbo * dt;
        }
        let drag = surface.rolling_drag.max(0.0) + if controls.drift { 0.055 } else { 0.0 };
        self.speed -= self.speed * drag * dt;
        self.speed = self.speed.clamp(-top_reverse, top_forward);
        self.boost_timer = (self.boost_timer - dt).max(0.0);
        let longitudinal_accel = (self.speed - old_speed) / dt.max(0.001);

        // Ackermann-like response: wheel lock reduces at speed while yaw rate remains speed-driven.
        let max_steer = 0.58 / (1.0 + self.speed.abs() * 0.035);
        let target_steer = steer * max_steer;
        self.steer += (target_steer - self.steer) * (1.0 - (-14.0 * dt).exp());
        let yaw_rate = if rig.wheelbase > 0.01 { self.speed / rig.wheelbase * self.steer.tan() } else { 0.0 };
        let lateral_accel = yaw_rate * self.speed;

        let drift_active = controls.drift && self.speed.abs() > 3.0 && throttle.abs() > 0.2 && self.steer.abs() > 0.12;
        if drift_active {
            self.boost_charge = (self.boost_charge + dt * (0.18 + self.steer.abs() * 0.16)).min(1.0);
        } else if self.drifting && self.boost_charge >= 0.30 {
            // Releasing a sustained drift converts charge into a short mini-turbo.
            self.boost_timer = 0.85;
            self.boost_charge = 0.0;
        } else {
            self.boost_charge = (self.boost_charge - dt * 0.08).max(0.0);
        }
        self.drifting = drift_active;

        let lateral_target = if controls.drift {
            -yaw_rate * self.speed * (0.22 + 0.18 * grip)
        } else {
            0.0
        };
        let lateral_response = if controls.drift { 1.0 - (-2.8 * dt).exp() } else { 1.0 - (-grip * 8.0 * dt).exp() };
        self.lateral_speed += (lateral_target - self.lateral_speed) * lateral_response;
        let forward = V3 { x: self.yaw.cos(), y: 0.0, z: self.yaw.sin() };
        let side = V3 { x: -self.yaw.sin(), y: 0.0, z: self.yaw.cos() };
        self.position += (forward * self.speed + side * self.lateral_speed) * dt;
        self.yaw += yaw_rate * dt;
        self.wheel_spin += self.speed / rig.wheel_radius.max(0.05) * dt;

        if let Some(ground) = surface.ground_y {
            // Bounded suspension response clears half/full-block steps smoothly without snapping.
            let delta = ground - self.position.y;
            let max_step = 5.5 * dt;
            self.position.y += delta.clamp(-max_step, max_step);
            if delta.abs() < 0.04 { self.position.y = ground; }
            self.vertical_speed = 0.0;
        } else {
            self.vertical_speed = (self.vertical_speed - 19.6 * dt).max(-36.0);
            self.position.y += self.vertical_speed * dt;
        }

        let target_pitch = surface.pitch + (-longitudinal_accel * 0.006).clamp(-0.10, 0.10);
        let target_roll = surface.roll + (lateral_accel * 0.004).clamp(-0.16, 0.16);
        let body_response = 1.0 - (-5.5 * dt).exp();
        self.pitch += (target_pitch - self.pitch) * body_response;
        self.roll += (target_roll - self.roll) * body_response;
        let target_lower = if controls.lower { 1.0 } else { 0.0 };
        self.lowered += (target_lower - self.lowered) * (1.0 - (-5.0 * dt).exp());

        let yaw_q = Q::axis(V3 { x: 0.0, y: 1.0, z: 0.0 }, self.yaw);
        let chassis_q = yaw_q
            .mul(Q::axis(V3 { x: 1.0, y: 0.0, z: 0.0 }, self.roll))
            .mul(Q::axis(V3 { x: 0.0, y: 0.0, z: 1.0 }, self.pitch));
        let mut transforms = [Transform::default(); 6];
        for (index, transform) in transforms.iter_mut().enumerate() {
            let mut local = rig.offsets[index];
            if index == 0 { local.y -= self.lowered * 0.12; }
            let mut rotation = chassis_q;
            if (1..=4).contains(&index) {
                // Steering about local Y; wheel spin about the wheel mesh's axle (+Z).
                let steering = if index <= 2 { Q::axis(V3 { x: 0.0, y: 1.0, z: 0.0 }, self.steer) } else { Q::ID };
                let spin_rate = if controls.drift && self.speed.abs() > 0.1 { 1.35 } else { 1.0 };
                let spin = Q::axis(V3 { x: 0.0, y: 0.0, z: 1.0 }, self.wheel_spin * spin_rate);
                rotation = chassis_q.mul(steering).mul(spin);
            } else if index == 5 {
                // The steering mesh is built in the YZ plane, so its column axis is local +X.
                rotation = chassis_q.mul(Q::axis(V3 { x: 1.0, y: 0.0, z: 0.0 }, self.steer * 1.8));
            }
            transform.position = self.position + chassis_q.rotate(local);
            transform.rotation = rotation;
        }
        let dirty = !self.has_last || transforms.iter().zip(self.last.iter()).any(|(next, old)| {
            (next.position - old.position).len() > 0.0002 || quaternion_diff(next.rotation, old.rotation) > 0.0001
        });
        if dirty { self.last = transforms; self.has_last = true; }
        TickResult { dirty, fine_detail: nearest_player <= 48.0, transforms }
    }
}
fn approach_zero(value: f32, amount: f32) -> f32 {
    if value > 0.0 { (value - amount).max(0.0) } else { (value + amount).min(0.0) }
}
fn quaternion_diff(a: Q, b: Q) -> f32 {
    // q and -q represent the same rotation; use the absolute dot to avoid false dirty updates.
    let dot = (a.x*b.x + a.y*b.y + a.z*b.z + a.w*b.w).abs().clamp(0.0, 1.0);
    1.0 - dot
}

#[cfg(test)]
mod tests {
    use super::*;
    const RIG_JSON: &str = r#"{"wheel_radius":0.46,"wheelbase":2.9,"track":1.76,"driver_seat":[-0.55,0.62,-0.39],"parts":[{"offset":[0,0,0]},{"offset":[1.42,0.46,0.88]},{"offset":[1.42,0.46,-0.88]},{"offset":[-1.48,0.46,0.88]},{"offset":[-1.48,0.46,-0.88]},{"offset":[0.63,0.95,-0.39]}]}"#;
    fn rig() -> Rig { Rig::from_json(RIG_JSON).unwrap() }

    #[test]
    fn parses_all_parts_and_driver_seat() {
        let parsed = rig();
        assert_eq!(parsed.offsets[1].x, 1.42);
        assert_eq!(parsed.offsets[5].z, -0.39);
        assert_eq!(parsed.driver_seat, V3 { x: -0.55, y: 0.62, z: -0.39 });
    }
    #[test]
    fn maps_requested_keys() {
        let input = Controls::from_keys(true, true, false, false, true, true);
        assert_eq!((input.throttle, input.steer), (1.0, 1.0));
        assert!(input.drift && input.lower);
    }
    #[test]
    fn acceleration_is_progressive_and_capped_at_tuned_top_speed() {
        let mut car = Vehicle::default();
        for _ in 0..600 { car.tick(Controls { throttle: 1.0, ..Controls::default() }, Surface::default(), &rig(), 0.05, 8.0); }
        assert!(car.speed <= 88.0 && car.speed > 85.0);
        assert!(car.speed * 3.6 > 300.0);
    }
    #[test]
    fn braking_then_opposite_throttle_transitions_through_zero() {
        let mut car = Vehicle::default();
        car.speed = 12.0;
        for _ in 0..20 { car.tick(Controls::from_keys(false, false, true, false, false, false), Surface::default(), &rig(), 0.05, 4.0); }
        assert!(car.speed < 0.0);
    }
    #[test]
    fn drift_charges_and_release_triggers_short_turbo() {
        let mut car = Vehicle::default();
        car.speed = 15.0;
        let drift = Controls { throttle: 1.0, steer: 0.8, drift: true, ..Controls::default() };
        for _ in 0..30 { car.tick(drift, Surface::default(), &rig(), 0.05, 8.0); }
        assert!(car.boost_charge > 0.3 && car.lateral_speed.abs() > 0.1);
        car.tick(Controls { throttle: 1.0, ..Controls::default() }, Surface::default(), &rig(), 0.05, 8.0);
        assert!(car.boost_timer > 0.0);
    }
    #[test]
    fn ground_snap_handles_steps_with_bounded_suspension_and_slopes_lean_body() {
        let mut car = Vehicle::default();
        let ground = Surface { ground_y: Some(1.0), ..Surface::default() };
        car.tick(Controls::default(), ground, &rig(), 0.05, 10.0);
        assert!(car.position.y > 0.0 && car.position.y < 0.5);
        for _ in 0..4 { car.tick(Controls::default(), ground, &rig(), 0.05, 10.0); }
        assert!((car.position.y - 1.0).abs() < 0.01);
        let tilted = Surface { pitch: 0.12, roll: -0.1, ..Surface::default() };
        car.tick(Controls::default(), tilted, &rig(), 0.05, 10.0);
        assert!(car.pitch > 0.0 && car.roll < 0.0);
    }
    #[test]
    fn stationary_tick_skips_redundant_updates() {
        let mut car = Vehicle::default();
        let first = car.tick(Controls::default(), Surface::default(), &rig(), 0.05, 8.0);
        let second = car.tick(Controls::default(), Surface::default(), &rig(), 0.05, 8.0);
        assert!(first.dirty);
        assert!(!second.dirty);
    }
}
