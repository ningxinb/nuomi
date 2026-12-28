//! Time in seconds, distance in logical pixels. Stride length grows with ground speed.
use std::f64::consts::TAU;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Rub,
    Leap,
    Wave,
    Groom,
    Scratch(bool),
    Yawn,
    Stretch,
    Snack,
    Yarn,
    Bath,
    Celebrate,
}
impl Gesture {
    fn duration(self) -> f64 {
        match self {
            Self::Leap => 1.15,
            Self::Rub => 1.65,
            Self::Wave => 2.1,
            Self::Groom => 3.2,
            Self::Scratch(_) => crate::scratch::DURATION,
            Self::Yawn => 2.6,
            Self::Stretch => 2.8,
            Self::Snack => 2.8,
            Self::Yarn => 2.45,
            Self::Bath => 2.6,
            Self::Celebrate => 2.1,
        }
    }
}

pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub fn smooth(x: f64) -> f64 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
pub fn beat(q: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    smooth((q - a) / (b - a)) * smooth((d - q) / (d - c))
}
fn follow(src: f64, dst: f64, rate: f64, dt: f64) -> f64 {
    mix(dst, src, (-rate * dt).exp())
}

#[derive(Clone)]
pub struct Motion {
    pub t: f64,
    pub cat: crate::instinct::Language,
    pub gaze: (f64, f64),
    pub rest: f64,
    pub held: f64,
    pub swing: f64,
    pub walk: f64,
    pub facing: f64,
    pub stride: f64,
    pub feet: crate::stride::Contacts,
    pub tail_lag: f64,
    pub tail_low: f64,
    pub tail_side: f64,
    pub pivot: f64,
    pub projection: (f64, f64),
    pub pads: Option<[crate::stride::Pad; 4]>,
    pub subpixel: (f64, f64),
    pub load: f64,
    pub travel: f64,
    pub glance: f64,
    pub flight: Option<f64>,
    pub impact: f64,
    speed: f64,
    intent: f64,
    pub stalk: f64,
    pub pounce: f64,
    pub wiggle: f64,
    pub run: f64,
    pub slope: f64,
    pub air: f64,
    pub pitch: f64,
    pub crouch: f64,
    pub perch: f64,
    pub sniff: f64,
    pub landing: f64,
    pub gesture: Option<(Gesture, f64)>,
    velocity: f64,
    drag_impulse: f64,
    release: f64,
    jump_landing: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            t: 0.,
            cat: Default::default(),
            gaze: (0., 0.),
            rest: 0.,
            held: 0.,
            swing: 0.,
            walk: 0.,
            facing: -1.,
            stride: 0.,
            feet: Default::default(),
            tail_lag: 0.,
            tail_low: 0.,
            tail_side: 1.,
            pivot: 0.,
            projection: (-1., 0.),
            pads: None,
            subpixel: (0., 0.),
            load: 0.,
            travel: 0.,
            glance: 0.,
            flight: None,
            impact: 0.,
            speed: 0.,
            intent: 0.,
            stalk: 0.,
            pounce: 0.,
            wiggle: 0.,
            run: 0.,
            slope: 0.,
            air: 0.,
            pitch: 0.,
            crouch: 0.,
            perch: 0.,
            sniff: 0.,
            landing: 0.,
            gesture: None,
            velocity: 0.,
            drag_impulse: 0.,
            release: 9.,
            jump_landing: false,
        }
    }
}
impl Motion {
    pub fn play(&mut self, g: Gesture) {
        self.gesture = Some((g, 0.))
    }
    pub fn progress(&self, g: Gesture) -> f64 {
        self.gesture.filter(|(a, _)| *a == g).map_or(0., |(_, q)| q)
    }
    pub fn tug(&mut self, dx: f64) {
        self.gesture = None;
        self.drag_impulse = (self.drag_impulse + dx * 0.013).clamp(-1., 1.);
    }
    pub fn drop_paws(&mut self) {
        self.release = 0.;
        self.jump_landing = false;
        self.impact = 0.;
        self.drag_impulse = 0.;
        self.pads = None;
    }
    pub fn step(&mut self, dt: f64, sleep: bool, lift: bool, look: Option<(f64, f64)>) {
        self.t += dt;
        self.release += dt;
        if let Some((a, q)) = self.gesture {
            let q = q + dt / a.duration();
            self.gesture = (q < 1.).then_some((a, q));
        }
        let target = if sleep && !lift { 1. } else { 0. };
        self.rest = follow(self.rest, target, if lift { 10. } else { 4.6 }, dt);
        self.held = follow(
            self.held,
            if lift { 1. } else { 0. },
            if lift { 14. } else { 19. },
            dt,
        );
        let q = self.release;
        if self.jump_landing {
            self.impact = 1. - smooth((q - 0.09) / 0.18);
            self.landing =
                beat(q, 0., 0.085, 0.11, 0.24) * 0.88 - beat(q, 0.21, 0.31, 0.34, 0.53) * 0.16;
        } else {
            self.landing =
                beat(q, 0.06, 0.16, 0.18, 0.35) * 0.95 - beat(q, 0.28, 0.39, 0.41, 0.63) * 0.23;
        }
        // Integrate a damped pendulum in small steps even at low redraw rates.
        let steps = (dt * 120.).ceil().max(1.) as u32;
        let h = dt / steps as f64;
        for _ in 0..steps {
            self.velocity += (100. * (self.drag_impulse - self.swing) - 11. * self.velocity) * h;
            self.swing += self.velocity * h;
            self.drag_impulse *= (-7. * h).exp();
        }
        let t = self.t;
        let (x, y) = look.unwrap_or_else(|| {
            let side = beat(t % 13., 1.7, 2.2, 3.2, 3.6) - beat(t % 13., 6.8, 7.1, 8.7, 9.2);
            (
                0.54 * side - 0.16 * (t * 1.26).sin(),
                -0.18 * side.abs() + 0.16 * (t * 1.64).sin(),
            )
        });
        self.gaze = (
            follow(self.gaze.0, x, 12., dt),
            follow(self.gaze.1, y, 12., dt),
        );
    }
    // Phase is integrated by travelled distance. Feet use the very same
    // stride length for the stance part of each step.
    pub fn stride_length(&self) -> f64 {
        84. + 88. * self.run - 12. * self.stalk
    }
    // The gaze anticipates a change in heading, then the shoulders turn
    // and finally the hips and tail follow. Intent lasts one update.
    pub fn aim(&mut self, dx: f64) {
        if dx.abs() > 8. {
            self.intent = dx.signum()
        }
    }
    pub fn rear_lift(&self) -> f64 {
        self.impact * (1. - smooth(self.release / 0.082))
    }
    pub fn in_flight(&mut self, q: f64, apex: f64) {
        self.flight = Some(q);
        self.air = beat(q, 0., 0.18, 0.83, 1.);
        // The peak comes early on a drop and late on a climb.
        let centre = apex.clamp(0.28, 0.72);
        self.pitch = (2. * smooth(0.5 + (q - centre) / 0.73) - 1.) * self.air * 0.78;
    }
    pub fn drive(&mut self, dt: f64, vx: f64, vy: f64, distance: f64) {
        let speed = vx.hypot(vy);
        let impulse = ((speed - self.speed) / dt.max(0.004) / 850.).clamp(-1., 1.);
        self.speed = speed;
        self.load = follow(self.load, impulse, 11., dt);
        let airborne = self.flight.is_some();
        let target = smooth(speed / 42.)
            .max(self.crouch)
            .max(self.stalk)
            .max(self.pounce)
            .max(self.impact)
            .max(if airborne { 1. } else { self.air });
        // Cap the rotation per frame even when the start of a sprint or
        // the first frame after idling has an unusually long time step.
        let rising = target > self.walk;
        let limit = (if rising { 4.7 } else { 4.25 }) * dt;
        let delta = follow(self.walk, target, if rising { 19. } else { 14. }, dt) - self.walk;
        self.walk = (self.walk + delta.clamp(-limit, limit)).clamp(0., 1.);
        self.travel = follow(
            self.travel,
            smooth(speed / 47.),
            if speed > 40. { 13. } else { 20. },
            dt,
        );
        self.run = follow(self.run, smooth((speed - 110.) / 250.), 7., dt);
        if target < 0.001 && self.walk < 0.022 {
            self.walk = 0.;
        }
        if vx.abs() > 0.01 && self.walk <= limit + 0.0001 && self.pads.is_none() {
            self.facing = vx.signum()
        }
        let intent = if self.intent != 0. {
            self.intent
        } else if speed > 20. {
            self.facing
        } else {
            0.
        };
        self.intent = 0.;
        self.pivot = follow(
            self.pivot,
            if intent * self.facing < 0. { 1. } else { 0. },
            12.,
            dt,
        );
        let preview = if intent * self.facing < 0. {
            intent * 0.48
        } else {
            intent * (1. - self.walk) * 0.36
        };
        self.glance = follow(self.glance, preview, 17., dt);
        self.tail_side = follow(self.tail_side, mix(1., -self.facing, self.walk), 11., dt);
        self.slope = follow(self.slope, vy / speed.max(10.), 9., dt);
        // A screen-vertical step is foreshortened. Use the same projection
        // for swing targets and cadence, preserving the true travel vector.
        let metric = vx.hypot(vy * 2.2);
        let delta = if speed > 0.0001 {
            self.projection = (vx / metric, vy / metric);
            (distance * vx / speed, distance * vy / speed)
        } else {
            (0., 0.)
        };
        let distance = if speed > 0.0001 {
            distance * metric / speed
        } else {
            0.
        };
        let low = self
            .air
            .max(self.stalk)
            .max(self.pounce)
            .max(self.run * self.walk);
        self.tail_low = follow(
            self.tail_low,
            low,
            if low > self.tail_low { 14. } else { 5.6 },
            dt,
        );
        let length = self.stride_length();
        self.stride = (self.stride + distance * TAU / length) % TAU;
        self.feet
            .advance(distance, length, self.stride / TAU, self.run);
        if delta.1 < 0. {
            if let Some(pads) = &self.pads {
                self.feet.release_on_climb(pads, delta.1);
            }
        }
        self.pads = crate::stride::place(self, delta);
        let sway = (self.stride - 0.55).sin() * (0.45 + self.run * 0.55);
        self.tail_lag = follow(self.tail_lag, sway * self.walk - self.pitch * 1.6, 10., dt);
    }
    pub fn grounded(&mut self) {
        self.flight = None;
        self.air = 0.;
        self.pitch = 0.;
        self.crouch = 0.;
        self.stalk = 0.;
        self.pounce = 0.;
        self.wiggle = 0.;
    }
    pub fn land(&mut self) {
        self.grounded();
        self.jump_landing = true;
        self.impact = 1.;
        self.release = 0.;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stride_uses_distance() {
        let mut m = Motion::default();
        m.drive(0.1, -84., 0., 42.);
        assert!((m.stride - TAU / 2.).abs() < 0.0001);
        m.drive(0.4, 0., 0., 0.);
        assert!(m.walk < 0.03);
    }
    #[test]
    fn turns_are_bounded_and_the_tail_follows_the_hips() {
        let mut m = Motion::default();
        m.facing = 1.;
        let dt = 1. / 60.;
        for i in 0..55 {
            let old = m.walk;
            m.drive(dt, 200., 0., 200. * dt);
            assert!((m.walk - old).abs() < 0.095);
            if i == 6 {
                assert!(m.tail_side > 1. - 2. * m.walk)
            }
        }
        assert!(m.tail_side < -0.95);
        for _ in 0..22 {
            m.aim(-1e2);
            m.drive(dt, 0., 0., 0.);
        }
        assert!(m.glance < -0.4 && m.walk < 0.05 && m.travel < 0.02);
    }
    #[test]
    fn jump_recovery_does_not_compress_twice() {
        let mut m = Motion::default();
        m.land();
        for i in 1..=65 {
            m.step(0.01, false, false, None);
            if i >= 24 {
                assert!(m.landing <= 0.);
            }
        }
        assert_eq!((m.landing, m.impact), (0., 0.));
        m.drop_paws();
        m.step(0.16, false, false, None);
        assert!(m.landing > 0.8);
    }
    #[test]
    fn soft_landing() {
        let mut m = Motion::default();
        m.tug(60.);
        m.step(0.15, false, true, None);
        assert!(m.held > 0.8 && m.swing > 0.1);
        m.drop_paws();
        m.step(0.16, false, false, None);
        assert!(m.landing > 0.8);
        m.step(1.2, false, false, None);
        assert!(m.landing == 0. && m.swing.abs() < 0.01);
    }
}
