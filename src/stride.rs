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
    let lead = mix(mix(0.20, 0.5, trot), 0.46, gallop);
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
                // Use a periodic correction, continuous even when the
                // new beat is half a stride away. A small forward bias
                // keeps the paw from hanging in the air at that point.
                let error = phase - offset - (*p + travel) / length;
                let (sin, cos) = (TAU * error).sin_cos();
                // The correction only acts while the paw is moving freely.
                let adjust = (0.50 * sin + 0.10 * (1. - cos)) * (PI * u).sin();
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
        cycle(self.phases[i] / self.length, self.length, run, front)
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
    let load = |p: Step| (1. - smooth(p.lift / 5.)) * (1. - (p.reach / 24.).powi(2)).max(0.);
    let pair = |front| {
        let (a, b) = (paw(front, true), paw(front, false));
        (
            (a.reach + b.reach) * 0.5,
            (a.lift + b.lift) * 0.5,
            load(a) + load(b),
        )
    };
    let ((back, rear_lift, pelvis), (front, front_lift, shoulder)) = (pair(false), pair(true));
    let power = m.walk * m.travel * (1. - m.air) * (1. - 0.72 * m.crouch);
    let gallop = smooth((m.run - 0.3) / 0.7);
    let crouch = 1. - m.stalk * 0.55;
    let arch = ((back - front) / 47.).clamp(-1., 1.) * power * (0.24 + 0.76 * m.run);
    // The leg is longest at mid-stance. Shoulder blades roll over that
    // support; the opposite pair absorbs weight on the following beat.
    let roll = power * crouch * (1. - gallop);
    let weight = (rear_lift + front_lift) / 2.;
    Spine {
        arch,
        hip: roll * (0.53 - pelvis) * 3.2
            + power * (back * 0.09 - rear_lift * 0.18 - 2. * gallop * arch),
        shoulder: roll * (0.53 - shoulder) * 3.4
            + power * (front * 0.09 - front_lift * 0.17 + 3.5 * gallop),
        bob: power
            * crouch
            * ((m.stride * 2. - 0.55).cos() * (1.16 - m.run) + (5. - weight) * m.run * 0.64),
        length: power * (1. - m.run) * 2.6 - arch * 8.2 + m.air * 5. - m.crouch * 2.
            + 3. * m.pounce,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub reach: f64,
    pub lift: f64,
    pub curl: f64,
}

fn cycle(phase: f64, length: f64, run: f64, front: bool) -> Step {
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
        // In world coordinates the paw traverses one stride between two
        // stationary contacts. Both the offset and its slope vanish at the
        // ends. A single broad arc replaces the reach boost at mid-swing.
        let (sin, cos) = (PI * u).sin_cos();
        let arc = sin * sin;
        let lead = if front { 11. } else { -9. };
        let push = run * (lead - 19. * cos);
        let wrist = if front { -2.5 } else { 1.4 - 2.2 * cos };
        let reach = length * smooth(u) - (length - CONTACT) * u - CONTACT * 0.5
            + arc * (push + (1. - run) * wrist);
        let height = if front {
            10.5 + 10. * run
        } else {
            10. + 8. * run
        };
        Step {
            reach,
            lift: height * arc * (1. + 0.22 * cos),
            curl: arc * (0.65 - u) * if front { 2.4 } else { 2.55 },
        }
    }
}
pub fn step(m: &Motion, front: bool, near: bool) -> Step {
    let mut s = m.feet.paw(m.run, front, near);
    let stagger = if near { 1. } else { -1. };
    s.curl *= 1. - 0.26 * m.stalk;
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
    // Where the swing curve would put a foot without its contact lock.
    nominal: (f64, f64),
    // Side-view weight and extra clearance from a pivot step.
    turn: f64,
    turn_lift: f64,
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

// At the centre of a turn, the two sides exchange near/far roles.
// Share the same front-view contacts on both halves of the turn.
fn face_on(facing: f64, i: usize) -> (f64, f64) {
    let x = [41., -18., -41., 18.][i];
    (facing * x, if i % 2 == 1 { -10. } else { -12. })
}

pub fn target(m: &Motion, i: usize, s: Step) -> Pad {
    let w = m.walk;
    let d = m.facing;
    let front = i % 2 == 1;
    let near = i >= 2;
    let offset = if near { 1. } else { -1. };
    let socket = if front { 31. } else { -38. };
    let (start_x, start_y) = face_on(d, i);
    // Feet step around the turn in pairs. Bring the far forepaw across
    // first, then the hips. A zero-height foot is never swept sideways.
    let t = match i {
        1 => w / 0.76,
        2 => (w - 0.38) / 0.61,
        0 => (w - 0.07) / 0.86,
        _ => (w - 0.25) / 0.73,
    };
    let u = smooth(t);
    let over = if (0.0..1.).contains(&t) {
        (t * PI).sin().powi(2)
    } else {
        0.
    };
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
    let x = mix(start_x, x, u);
    let y = mix(start_y, y, u) - lift;
    Pad {
        x,
        y,
        nominal: (x, y),
        turn: u,
        turn_lift: lift,
        free: if let Some(q) = m.flight {
            smooth(q / if front { 0.13 } else { 0.18 })
        } else {
            smooth((lift + s.lift * u) / 5.)
        },
    }
}

pub fn place(m: &Motion, delta: (f64, f64)) -> Option<[Pad; 4]> {
    if m.walk == 0. {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let mut next = target(m, i, step(m, i % 2 == 1, i >= 2));
        if let Some(pads) = &m.pads {
            let prev = pads[i];
            if prev.free == 0. && next.free == 0. {
                // Exact inverse displacement while supporting the body.
                next.x = prev.x - delta.0;
                next.y = prev.y - delta.1;
            } else if next.turn < prev.turn && m.flight.is_none() {
                // Brake into a front view from the actual planted position,
                // not from a stride target that collapses with the speed.
                let (start_x, start_y) = face_on(m.facing, i);
                let remain = next.turn / prev.turn;
                next.x = mix(start_x, prev.x - delta.0, remain);
                next.y = mix(start_y, prev.y - delta.1 + prev.turn_lift, remain) - next.turn_lift;
            } else if next.turn > prev.turn && m.flight.is_none() {
                // On the way out, let go as that paw steps around the turn.
                let remain = (1. - next.turn) / (1. - prev.turn);
                next.x += (prev.x - prev.nominal.0) * remain;
                next.y += (prev.y - prev.nominal.1) * remain;
            } else if next.free > prev.free && prev.free < 1. {
                // Fade only the discrepancy left by a locked paw (for
                // instance after a change in direction). Blending the whole
                // previous pose delays liftoff, then rushes the first step.
                let remain = (1. - next.free) / (1. - prev.free);
                next.x += (prev.x - prev.nominal.0) * remain;
                let clear = smooth((prev.y - delta.1 - 1.) / 6.);
                next.y += (prev.y - prev.nominal.1) * remain.min(1. - clear);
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
    fn paws_ease_off_the_floor_and_back_onto_it() {
        // Bound the change in world-space velocity between consecutive
        // 60 Hz frames. A late release appears as a spike just after lift.
        for (speed, stalk, limit) in [
            (51., 1., 0.8),
            (103., 0., 1.5),
            (210., 0., 2.),
            (365., 0., 3.),
        ] {
            let mut m = Motion::default();
            let mut previous = [(0., 0.); 4];
            let mut velocity = previous;
            let dx = speed / 60.;
            for frame in 0..420 {
                m.stalk = stalk;
                m.drive(1. / 60., speed, 0., dx);
                let Some(pads) = m.pads else { continue };
                for (i, pad) in pads.iter().enumerate() {
                    let v = (dx + pad.x - previous[i].0, pad.y - previous[i].1);
                    if frame > 180 {
                        let change = (v.0 - velocity[i].0).hypot(v.1 - velocity[i].1);
                        assert!(
                            change < limit,
                            "speed={speed}, paw={i}, frame={frame}, change={change}"
                        );
                    }
                    velocity[i] = v;
                    previous[i] = (pad.x, pad.y);
                }
            }
        }
    }

    #[test]
    fn accelerating_to_a_gallop_pairs_the_hindfeet() {
        let mut m = Motion::default();
        for frame in 0..180 {
            let speed = 100. + 265. * smooth((frame as f64 - 60.) / 22.);
            m.drive(1. / 60., speed, 0., speed / 60.);
        }
        let phases = m.feet.phases;
        let gap = |a: usize, b: usize| ((phases[a] - phases[b]) / m.feet.length).rem_euclid(1.);
        // Left/right are close together. Fore and hind beats alternate.
        assert!((0.07..0.15).contains(&gap(0, 2)));
        assert!((0.07..0.15).contains(&gap(1, 3)));
        assert!((0.40..0.54).contains(&gap(0, 1)));
    }

    #[test]
    fn a_pivot_steps_across_without_snapping_to_the_other_side() {
        use crate::behavior::{Brain, Field, Point};
        let field = Field {
            left: 130.,
            right: 638.,
            top: 0.,
            bottom: 216.,
            scale: 1.,
        };
        let mut brain = Brain::new(Point::new(196., 216.), 27);
        let mut m = Motion::default();
        let mut previous = [(0., 0.); 4];
        let mut velocity = previous;
        let mut reversed = false;
        for frame in 0..225 {
            let x = if frame < 141 { field.right } else { field.left };
            m.step(1. / 60., false, false, None);
            brain.approach(Point::new(x, 216.), 103., 1. / 60., field, &mut m);
            reversed |= m.facing < 0.;
            // Drawing order swaps left and right when the cat faces us.
            // Track each physical paw through that exchange.
            for i in 0..4 {
                let k = if m.facing > 0. { i } else { i ^ 2 };
                let (x, y) = m
                    .pads
                    .map_or_else(|| face_on(m.facing, k), |p| (p[k].x, p[k].y));
                let position = (brain.pos.x + x, y);
                let v = (position.0 - previous[i].0, position.1 - previous[i].1);
                if frame > 1 {
                    assert!(
                        (v.0 - velocity[i].0).hypot(v.1 - velocity[i].1) < 5.,
                        "frame={frame}, paw={i}"
                    );
                }
                previous[i] = position;
                velocity[i] = v;
            }
        }
        assert!(reversed);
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
                let s = cycle(i as f64 / length, length, run, false);
                assert!((s.reach + i as f64 - 23.).abs() < 1e-6);
                assert_eq!(s.lift, 0.);
            }
            let p = cycle(1. - 1e-6, length, run, false);
            let n = cycle(1e-6, length, run, false);
            assert!((n.reach - p.reach).abs() < 0.001);
            assert!(p.lift < 0.001);
        }
    }
}
