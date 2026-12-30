//! Grounded quadruped cycle. Positive X points toward the nose in limb space.
use crate::{
    draw::*,
    motion::{mix, smooth, Motion},
};
use std::f64::consts::{PI, TAU};

const CONTACT: f64 = 46.;

#[derive(Clone, Debug)]
pub struct Contacts {
    // Distance since touchdown in the current stride, in logical pixels.
    phases: [f64; 4],
    length: f64,
}

fn offsets(run: f64) -> [f64; 4] {
    let trot = smooth(run / 0.38);
    let gallop = smooth((run - 0.39) / 0.56);
    let lead = mix(mix(0.21, 0.5, trot), 0.48, gallop);
    let pair = mix(0.5, 0.105, gallop);
    [0., lead, pair, lead + pair]
}
impl Default for Contacts {
    fn default() -> Self {
        Self {
            phases: offsets(0.).map(|x| (-x).rem_euclid(1.) * 84.),
            length: 84.,
        }
    }
}
impl Contacts {
    pub fn advance(&mut self, travel: f64, length: f64, phase: f64, run: f64) {
        // The phase offset and stride length can change rapidly between gaits.
        // Keep a planted paw fixed in world space. Only airborne paws adjust
        // their swing time to catch up with the new beat.
        for (p, offset) in self.phases.iter_mut().zip(offsets(run)) {
            if *p >= CONTACT {
                let u = (*p - CONTACT) / (self.length - CONTACT);
                *p = CONTACT + u * (length - CONTACT);
                let error = (phase - offset - (*p + travel) / length + 0.5).rem_euclid(1.) - 0.5;
                let adjust = (error * 4.).clamp(-0.45, 0.8) * (PI * u).sin();
                *p += travel * adjust;
            }
            *p = (*p + travel).rem_euclid(length);
        }
        self.length = length;
    }
    pub fn release_on_climb(&mut self, pads: &[Pad; 4], dy: f64) {
        // A sharp upward turn can exhaust the vertical reach before the
        // nominal end of stance. Begin recovery early on that foot alone.
        for (phase, pad) in self.phases.iter_mut().zip(pads) {
            if pad.free == 0. && pad.y - dy > 3. && *phase < CONTACT {
                *phase = CONTACT + (self.length - CONTACT) * 0.12;
            }
        }
    }
    fn paw(&self, run: f64, front: bool, near: bool) -> Step {
        let i = front as usize + 2 * near as usize;
        cycle(self.phases[i] / self.length, self.length, run)
    }
}

// Shoulder and pelvis move around the paws, not the other way round.
pub struct Spine {
    pub arch: f64,
    pub hip: f64,
    pub shoulder: f64,
    pub bob: f64,
    pub length: f64,
}
pub fn spine(m: &Motion) -> Spine {
    let paw = |front, near| m.feet.paw(m.run, front, near);
    let pair = |front| {
        let (a, b) = (paw(front, true), paw(front, false));
        ((a.reach + b.reach) * 0.5, (a.lift + b.lift) * 0.5)
    };
    let ((back, rear_lift), (front, front_lift)) = (pair(false), pair(true));
    let power = m.walk * m.travel * (1. - m.air) * (1. - 0.72 * m.crouch);
    let gallop = smooth((m.run - 0.3) / 0.7);
    let crouch = 1. - m.stalk * 0.55;
    let arch = ((back - front) / 47.).clamp(-1., 1.) * power * (0.24 + 0.76 * m.run);
    let weight = (rear_lift + front_lift) / 2.;
    Spine {
        arch,
        hip: power * (back * 0.12 - rear_lift * 0.25 - 2. * gallop * arch),
        shoulder: power * (front * 0.11 - front_lift * 0.19 + 3.5 * gallop),
        bob: power
            * crouch
            * ((m.stride * 2. - 0.55).cos() * (1.8 - m.run) + (5. - weight) * m.run * 0.59),
        length: -arch * 9.2 + m.air * 5. - m.crouch * 2. + 3. * m.pounce,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub reach: f64,
    pub lift: f64,
    pub curl: f64,
}

fn cycle(phase: f64, length: f64, run: f64) -> Step {
    let q = phase.rem_euclid(1.);
    // Almost constant reach, shorter stance as the kitten accelerates.
    let stance = CONTACT / length;
    if q < stance {
        Step {
            reach: 23. - length * q,
            lift: 0.,
            curl: 0.,
        }
    } else {
        let u = (q - stance) / (1. - stance);
        // Cubic Hermite swing. Match ground velocity at liftoff and impact.
        let reach = CONTACT * (smooth(u) - 0.5)
            - (length - CONTACT) * u * (1. - u) * (1. - 2. * u)
            - 9. * run * (TAU * u).sin() * (PI * u).sin();
        let span = (u * PI).sin().powi(2);
        Step {
            reach,
            lift: (11. + run * 10.) * span * (1. + 0.22 * (PI * u).cos()),
            curl: span * (0.65 - u) * 2.,
        }
    }
}
pub fn step(m: &Motion, front: bool, near: bool) -> Step {
    let mut s = m.feet.paw(m.run, front, near);
    let stagger = if near { 1. } else { -1. };
    // In a gallop the forelegs extend past the muzzle while the hind
    // feet kick back. Fold them in tighter during the gathered suspension.
    let extension = if front { 1. } else { -1. };
    let swing = smooth(s.lift / 10.) * m.run;
    let reach = smooth(extension * s.reach / 23.);
    s.reach += extension * swing * (1. + reach * if front { 19. } else { 14. });
    // Flex the carpus on recovery. The longer hind foot folds more
    // sharply under the hock before it reaches forward.
    s.curl *= if front { 1.22 } else { 1.46 };
    s.lift *= if front { 1. + 0.10 * m.run } else { 0.92 };
    s.lift *= 1. - if front { 0.37 } else { 0.22 } * swing * reach;
    // Fold under the ribs as weight transfers to the hind legs.
    let tucked = m.crouch.max(m.landing.max(0.));
    s.reach = mix(s.reach, if front { 12. } else { 6. } + stagger * 6., tucked);
    s.lift *= (1. - tucked) * (1. - 0.52 * m.stalk);
    s.curl *= 1. - tucked;
    // Gather the last stride beneath the body rather than freezing
    // one paw in the swing position during a stop or a turn.
    let travel = m.travel.max(tucked);
    s.reach = mix(stagger * 6. + if front { 5. } else { 0. }, s.reach, travel);
    s.lift *= travel;
    s.curl *= travel;
    if let Some(q) = m.flight {
        let open = smooth(q / 0.22);
        let gather = smooth((q - 0.26) / 0.44);
        let landing = smooth((q - 0.67) / 0.33);
        let (reach, lift, curl) = if front {
            // Forefeet tuck briefly under the chin, then reach forward
            // and extend downward to find the landing surface.
            (
                mix(9., 36., gather) - landing * 15. + stagger * 6.,
                (20. + stagger * 4.) * (1. - landing),
                0.55 - gather * 0.88 + landing * 0.33,
            )
        } else {
            // Rear feet leave last, trail the body and only come under
            // the hips after the forefeet have found support.
            (
                -33. + gather * 39. + stagger * 6.,
                7. + gather * 14. - landing * 8. + stagger * 2.,
                -0.25 + gather * 0.75,
            )
        };
        s.reach = mix(s.reach, reach, open);
        s.lift = mix(s.lift, lift, open);
        s.curl = mix(s.curl, curl, open);
    } else if m.impact > 0. {
        let hold = m.impact;
        s.reach = mix(s.reach, (if front { 21. } else { 6. }) + stagger * 6., hold);
        if !front {
            let set = m.rear_lift();
            s.lift = (13. + stagger * 2.) * set;
            s.curl = 0.5 * set;
        } else {
            s.lift = 0.;
            s.curl = 0.;
        }
    }
    if front {
        s.reach = mix(s.reach, 46. - stagger * 13., m.pounce);
        s.lift = mix(s.lift, (12. - stagger * 3.) * m.air, m.pounce);
        s.curl = mix(s.curl, -0.16 * m.air, m.pounce);
    }
    if m.flight.is_none() && m.pounce > 0. && m.pounce < 1. {
        // Withdraw the nearer paw first. Each paw has a genuine return
        // arc, rather than dragging the two toes back across the floor.
        let t = 1. - m.pounce;
        let q = smooth((t - if near { 0. } else { 0.24 }) / 0.76);
        let up = (q * PI).sin().powi(2);
        if front {
            s.reach = mix(46. - stagger * 13., 5. + stagger * 6., q);
        }
        s.lift += up * if front { 13. } else { 7. };
        s.curl += up * 0.38;
    }
    s
}

// Pad centres are stored in screen axes, relative to the moving window's
// floor point. No body squash, turn or change of drawing scale may move them.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: f64,
    pub y: f64,
    // 0 is bearing weight. Release an old contact only on the upstroke.
    pub free: f64,
}

pub fn rotation(w: f64, front: bool) -> f64 {
    if front {
        smooth(w / 0.9)
    } else {
        smooth((w - 0.08) / 0.92)
    }
}
pub fn width(w: f64) -> f64 {
    1. - 0.075 * w
}
pub fn shift(m: &Motion) -> f64 {
    6. * m.walk * m.facing
}

pub fn target(m: &Motion, i: usize, s: Step) -> Pad {
    let w = m.walk;
    let d = m.facing;
    let front = i % 2 == 1;
    let near = i >= 2;
    let offset = if near { 1. } else { -1. };
    let socket = if front { 31. } else { -38. };
    let start = offset * if front { 18. } else { -41. };
    // Feet step around the turn in pairs. Bring the far forepaw across
    // first, then the hips. A zero-height foot is never swept sideways.
    let u = match i {
        1 => smooth(w / 0.63),
        2 => smooth((w - 0.51) / 0.49),
        0 => smooth((w - 0.13) / 0.72),
        _ => smooth((w - 0.36) / 0.61),
    };
    let over = if u == 1. { 0. } else { (u * PI).sin().powi(2) };
    let lift = [10., 13., 6., 8.][i] * over;
    let air = m.flight.is_some();
    let jump = if air || m.impact > 0. || m.pounce > 0. {
        1.
    } else {
        0.
    };
    let aligned = (m.projection.0 * d).max(0.);
    let direction = mix(1., aligned, m.travel * (1. - jump));
    let slope = m.projection.1 * m.travel * (1. - jump);
    let x = d * (6. + width(1.) * (socket + offset * 3.5 + 2.) + direction * s.reach);
    let ground = if near { -9. } else { -13.5 };
    let y = ground - s.lift + slope * s.reach.clamp(-23., 23.);
    Pad {
        x: mix(d * start, x, u),
        y: mix(if front { -10. } else { -12. }, y, u) - lift,
        free: if let Some(q) = m.flight {
            smooth(q / if front { 0.13 } else { 0.18 })
        } else {
            // Keep the toes down through the last fraction of a pixel.
            smooth(((lift - 0.32).max(0.) + s.lift * u) / 4.68)
        },
    }
}

pub fn place(m: &Motion, delta: (f64, f64)) -> Option<[Pad; 4]> {
    if m.walk == 0. {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let mut next = target(m, i, step(m, i % 2 == 1, i >= 2));
        if let Some(prev) = m.pads.map(|pads| pads[i]) {
            if prev.free == 0. && next.free == 0. {
                // Exact inverse displacement while supporting the body.
                next.x = prev.x - delta.0;
                next.y = prev.y - delta.1;
            } else if next.free > prev.free && prev.free < 1. {
                // Carry the last contact into swing. Release its residual
                // error smoothly, reaching the new target by mid-swing.
                let r = (next.free - prev.free) / (1. - prev.free);
                next.x = mix(prev.x - delta.0, next.x, r);
                // Swing immediately clears the ground. On a steep climb,
                // do not keep lowering an unloaded paw past its full reach.
                let trailing = prev.y - delta.1;
                let clear = smooth((trailing - 1.) / 6.);
                next.y = mix(trailing, next.y, r.max(clear));
            }
        }
        next
    }))
}

pub struct Limb {
    pub root: (f64, f64),
    pub toe: (f64, f64),
    pub front: bool,
    pub near: bool,
    pub curl: f64,
}
impl Limb {
    // Bones and ankle are drawn as a continuous, tapered leg with a sock.
    // Fore elbows fold back, the stifle folds forward and the hock trails.
    pub fn draw(&self, c: &Canvas, m: &Motion, outline: bool) {
        let side = m.facing.signum();
        let (x, y) = self.root;
        let dx = (self.toe.0 - x) * side;
        let dy = self.toe.1 - y;
        // Bend perpendicular to the root-to-pad axis. A stretched leg
        // straightens, while a loaded hind leg folds at the knee and hock.
        let span = dx.hypot(dy).max(1.);
        let bend = smooth((63. - span) / 32.);
        let profile = smooth(m.walk);
        let joint_at = |t: f64, offset: f64| {
            (
                dx * t + offset * profile * dy / span,
                dy * t - offset * profile * dx / span,
            )
        };
        let (joint, hock) = if self.front {
            (
                joint_at(0.43, -3. - 11. * bend),
                joint_at(0.78, -1.5 + self.curl * 9.),
            )
        } else {
            (
                joint_at(0.39, 6.5 + 9. * bend),
                joint_at(0.72, -7. - 5. * bend - 3. * self.curl),
            )
        };
        let width = mix(
            if self.front { 22. } else { 24. },
            if self.front { 16. } else { 18. },
            profile,
        );
        let blend = |a: u32, b: u32| {
            let channel = |i: u32| {
                (mix(((a >> i) & 255) as f64, ((b >> i) & 255) as f64, profile) as u32) << i
            };
            channel(0) | channel(8) | channel(16)
        };
        let coat = blend(
            if self.front { 0xfffbf1 } else { m.look.leg() },
            if self.near {
                m.look.leg()
            } else {
                m.look.fur().point
            },
        );
        let sock = blend(0xfff9ec, if self.near { 0xfff8e5 } else { 0xf0c99f });
        let plus = if outline { 4.7 } else { 0. };
        let paint = |k| if outline { LINE } else { k };
        c.start(x, y, 1.);
        c.scale(side, 1.);
        c.path(0., 0.);
        c.curve(
            joint.0 * 0.4,
            joint.1 * 0.3,
            joint.0,
            joint.1 - 4.,
            joint.0,
            joint.1,
        );
        c.stroke(
            paint(coat),
            width + plus + profile * if self.front { 2. } else { 8. },
        );
        c.path(joint.0, joint.1);
        c.curve(joint.0, joint.1 + 3., hock.0, hock.1 - 2., hock.0, hock.1);
        c.stroke(paint(coat), width + plus);
        c.line(
            hock.0,
            hock.1,
            dx,
            dy,
            paint(sock),
            mix(22., 15.5, profile) + plus,
        );
        c.start(dx, dy, 1.);
        c.scale(mix(1.2, 1., profile), mix(1.53, 1., profile));
        c.rotate(self.curl * 0.92);
        c.path(-10., 1.);
        c.curve(-10., -8., -6., -9., 1., -8.);
        c.curve(12., -8., 15., -1., 12., 4.);
        c.curve(10., 7., 8., 7.6, 3., 7.6);
        c.curve(-4., 7.6, -9., 7.6, -10., 1.);
        c.close();
        if outline {
            c.stroke(LINE, 4.7)
        } else {
            c.paint(sock);
            c.path(6., 5.);
            c.to(5.6, 2.7);
            c.stroke(0xb57d5a, 1.3);
            c.path(10., 4.);
            c.to(9.4, 2.1);
            c.stroke(0xb57d5a, 1.2);
        }
        c.restore();
        c.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forefeet_land_before_hindfeet_and_keep_their_support() {
        let mut m = Motion::default();
        m.walk = 1.;
        m.in_flight(0.96, 0.5);
        assert!(step(&m, true, true).lift < step(&m, false, true).lift);
        m.land();
        let mut previous = 20.;
        for _ in 0..16 {
            assert!(step(&m, true, true).lift < 0.01);
            let rear = step(&m, false, true).lift;
            assert!(rear <= previous);
            previous = rear;
            m.step(1. / 60., false, false, None);
        }
        assert!(previous < 0.01);
    }
    #[test]
    fn changing_gears_does_not_drag_planted_paws() {
        let mut m = Motion::default();
        let mut checked = 0;
        for i in 0..360 {
            let before = m.feet.phases;
            let speed = 215. + 170. * (i as f64 * 0.07).sin();
            let dx = speed / 60.;
            m.drive(1. / 60., speed, 0., dx);
            for (old, new) in before.into_iter().zip(m.feet.phases) {
                if old + dx < CONTACT {
                    assert!((old + dx - new).abs() < 1e-6);
                    checked += 1;
                }
            }
        }
        assert!(checked > 400);
    }
    #[test]
    fn planted_feet_do_not_slide() {
        for run in [0., 0.35, 1.] {
            let length = 78. + run * 78.;
            for i in 0..44 {
                let s = cycle(i as f64 / length, length, run);
                assert!((s.reach + i as f64 - 23.).abs() < 1e-6);
                assert_eq!(s.lift, 0.);
            }
            let p = cycle(1. - 1e-6, length, run);
            let n = cycle(1e-6, length, run);
            assert!((n.reach - p.reach).abs() < 0.001);
            assert!(p.lift < 0.001);
        }
    }
}
