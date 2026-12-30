//! Ear scratching in seated, head-relative coordinates. Mirroring is applied
//! once, so left and right hind feet follow exactly the same arc.
use crate::{
    draw::{Canvas, LINE},
    motion::{beat, mix, smooth},
};
use std::f64::consts::PI;

pub const DURATION: f64 = 3.25;
type Point = (f64, f64);

#[derive(Default, Clone, Copy, Debug)]
pub struct Pose {
    pub lean: f64, // signed, toward the ear being scratched
    pub lift: f64,
    pub stroke: f64,
    pub pressure: f64,
    pub flick: f64,
    pub neck: f64,  // second bout moves down behind the jaw
    pub peek: f64,  // reopen only the far eye in the pause
    pub curl: f64,  // roll the chin up to expose the ear
    pub brace: f64, // step outward before sitting on the supporting hip
}

impl Pose {
    pub fn at(t: f64, side: f64) -> Self {
        // Weight transfers before the toes lift. Leave time for the paw
        // to settle before the shoulders return to the centre.
        let brace = beat(t, 0.02, 0.39, 2.72, 3.15);
        let lean = side * beat(t, 0., 0.57, 2.54, 3.16);
        let lift = beat(t, 0.23, 0.69, 2.28, 2.82);
        let curl = beat(t, 0.39, 0.86, 1.27, 1.64) + 0.72 * beat(t, 1.58, 1.89, 2.13, 2.52);
        let peek = beat(t, 1.30, 1.49, 1.58, 1.78);
        let neck = beat(t, 1.39, 1.73, 2.19, 2.49);
        // Round trips: drag the toes down through the fur, then circle
        // just clear of it. Each little flurry slows to a softer last rub.
        let mut stroke = 0.;
        let mut pressure = 0.;
        for (start, period, depth) in [
            (0.69, 0.19, 0.86),
            (0.88, 0.175, 1.),
            (1.055, 0.18, 0.93),
            (1.235, 0.225, 0.72),
            (1.625, 0.19, 0.95),
            (1.815, 0.18, 1.),
            (1.995, 0.245, 0.78),
        ] {
            let q = (t - start) / period;
            if (0.0..1.).contains(&q) {
                stroke = depth * (PI * q).sin().powi(2);
                pressure = beat(q, 0., 0.22, 0.44, 0.77);
                break;
            }
        }
        let flick = beat(t, 2.33, 2.43, 2.47, 2.63) + 0.38 * beat(t, 2.65, 2.73, 2.75, 2.90);
        Self {
            lean,
            neck,
            peek,
            curl,
            brace,
            lift,
            stroke,
            pressure,
            flick,
        }
    }

    pub fn ease(&mut self, next: Self, dt: f64) {
        // Do not low-pass the rapid strokes at the slower speed of the
        // shoulders. All fields fade out safely if an interaction interrupts.
        let slow = 1. - (-20. * dt).exp();
        let fast = 1. - (-95. * dt).exp();
        self.peek = mix(self.peek, next.peek, slow);
        self.neck = mix(self.neck, next.neck, slow);
        self.brace = mix(self.brace, next.brace, slow);
        self.curl = mix(self.curl, next.curl, slow);
        self.lean = mix(self.lean, next.lean, slow);
        self.lift = mix(self.lift, next.lift, slow);
        self.stroke = mix(self.stroke, next.stroke, fast);
        self.pressure = mix(self.pressure, next.pressure, fast);
        self.flick = mix(self.flick, next.flick, fast);
    }
    pub fn chest_shift(&self) -> f64 {
        -24. * self.lean
    }

    // Reach toward the supporting side one paw at a time. The offsets
    // are relative to the ground, independent of the moving shoulders.
    pub fn forepaw(&self, side: f64) -> Point {
        let (reach, step) = if side * self.lean < 0. {
            (42., smooth(self.brace * 2.))
        } else {
            (37., smooth(self.brace * 2. - 1.))
        };
        (-self.lean.signum() * step * reach, -6. * (PI * step).sin())
    }

    pub fn tilt(&self) -> f64 {
        self.lean
            * (0.23 + 0.36 * self.lift + 0.145 * self.curl + 0.022 * self.stroke
                - 0.105 * self.flick)
    }

    pub fn head_offset(&self) -> Point {
        (
            (-12. + 3. * self.curl + 1.1 * self.pressure) * self.lean,
            -6. * self.lean.abs() - 5. * self.lift + 3. * self.curl + self.stroke - 4. * self.flick,
        )
    }

    pub fn head_scale(&self) -> Point {
        (1. - 0.13 * self.lean.abs(), 1. - 0.09 * self.lean.abs())
    }

    pub fn eyelid(&self, side: f64, closed: f64) -> f64 {
        closed * (1. - 0.90 * self.peek * (-side * self.lean).max(0.))
    }

    pub fn ear(&self, side: f64) -> f64 {
        (side * self.lean).max(0.)
            * (7. * self.lift + 7. * self.curl + 3. * self.pressure + 13. * self.flick)
    }
}

// Work in a side view with the near hind leg on the right. The hock
// folds forward in front of the flank. The sole faces the viewer.
pub struct HindLeg {
    side: f64,
    lift: f64,
    knee: Point,
    heel: Point,
    tip: Point,
    pressure: f64,
}

fn between(a: Point, b: Point, q: f64) -> Point {
    (mix(a.0, b.0, q), mix(a.1, b.1, q))
}

impl HindLeg {
    const HIP: Point = (59., -38.);
    const THIGH: f64 = 29.;
    const SHIN: f64 = 39.;
    const CLEAR: f64 = 0.32;

    // Of the two circle intersections, choose the high knee. This keeps
    // the large muscles up by the flank when the paw flexes at the ankle.
    fn knee_at(heel: Point) -> Point {
        let (x, y) = Self::HIP;
        let dx = heel.0 - x;
        let dy = heel.1 - y;
        let d = dx.hypot(dy).max(0.01);
        let along = (Self::THIGH.powi(2) - Self::SHIN.powi(2) + d * d) / (2. * d);
        let out = (Self::THIGH.powi(2) - along * along).max(0.).sqrt();
        (
            x + (along * dx - out * dy) / d,
            y + (along * dy + out * dx) / d,
        )
    }

    pub fn solve(p: Pose, head: Point, tilt: f64) -> Self {
        let side = p.lean.signum();
        let f = p.lift;
        let (sin, cos) = (tilt * side).sin_cos();
        let (sx, sy) = p.head_scale();
        // The pads circle down the fur just below the ear, then release.
        let x = 71. - 9. * p.pressure + 2. * p.stroke + 1.5 * p.neck;
        let y = -18. + 10. * p.neck + (18. - 3. * p.neck) * p.stroke;
        let ear = (
            head.0 * side + sx * (x * cos - y * sin),
            head.1 + sy * (x * sin + y * cos),
        );
        // The toes travel farther than the hock in screen space. On the
        // downstroke the metatarsus tips toward us and foreshortens.
        let hock = (29. + (ear.0 - 15.) * 0.18, -28. + (ear.1 + 82.) * 0.32);
        let swing = (PI * f).sin();
        let heel = between((52., -14.), hock, smooth(f));
        let tip = (mix(31., ear.0, f) + 18. * swing, mix(-12., ear.1, f));
        Self {
            side,
            lift: f,
            knee: between((37., -29.), Self::knee_at(hock), smooth(f)),
            heel: (heel.0 + 6. * swing, heel.1),
            tip,
            pressure: p.pressure,
        }
    }
    pub fn side(&self) -> f64 {
        self.side
    }

    pub fn behind_body(&self, c: &Canvas, look: crate::appearance::Appearance) {
        if self.lift < Self::CLEAR {
            self.foot(c, look);
        }
    }

    // Rounded, striped thigh behind the raised foot.
    pub fn haunch(&self, c: &Canvas, look: crate::appearance::Appearance) {
        let (x, y) = self.knee;
        let (hx, hy) = self.heel;
        c.layer(smooth((self.lift - 0.20) / 0.42), || {
            c.scale(self.side, 1.);
            let edge = || {
                c.path(78., -36.);
                c.curve(78., -60., x + 16., y - 16., x, y - 11.);
                c.curve(x - 16., y - 6., hx - 9., hy - 3., hx - 4., hy + 5.);
                c.curve(hx + 3., hy + 16., 73., -9., 78., -36.);
            };
            edge();
            c.grad(y - 12., -y + 5., look.fur().light, look.leg());
            c.fill();
            c.save();
            edge();
            c.clip();
            if look.tabby() {
                for (u, v) in [(x + 6., y - 14.), (x + 19., y - 14.), (x + 30., y - 8.)] {
                    c.path(u, v);
                    c.curve(u + 6., v + 16., u - 4., v + 23., u - 3., v + 35.);
                    c.curve(u + 6., v + 26., u + 14., v + 12., u + 11., v);
                    c.paint(look.fur().mark);
                }
            }
            c.restore();
            c.path(76., -48.);
            c.curve(72., -64., x + 14., y - 15., x, y - 11.);
            c.curve(x - 16., y - 6., hx - 9., hy - 3., hx - 4., hy + 5.);
            c.stroke(LINE, 2.9);
        });
    }

    pub fn raised_foot(&self, c: &Canvas, look: crate::appearance::Appearance) {
        c.save();
        if self.lift < Self::CLEAR {
            let r = 58. * smooth(self.lift / Self::CLEAR);
            c.oval(self.side * 67., -7., r, r);
            c.clip();
        }
        self.foot(c, look);
        c.restore();
    }

    fn foot(&self, c: &Canvas, look: crate::appearance::Appearance) {
        let (x, y) = self.tip;
        let dx = self.heel.0 - x;
        let dy = self.heel.1 - y;
        let len = dx.hypot(dy);
        let press = self.pressure;
        let f = self.lift;
        c.save();
        c.scale(self.side, 1.);
        c.at(x, y);
        c.rotate(-dx.atan2(dy));
        let width = 12. + f + press;
        let shape = || {
            c.path(-width, 14.);
            c.curve(-width - 0.5, 9., -11., 5., -8., 5.);
            c.curve(-7., 1., -4., 0., -1., 1.);
            c.curve(3., -2., 7., 0., 8., 4.);
            c.curve(width, 5., width, 12., width, 17.);
            c.curve(width + 3., len * 0.62, 12., len - 4., 7., len + 4.);
            c.curve(4., len + 11., -6., len + 10., -8., len + 3.);
            c.curve(-11., len - 5., -7.5, len * 0.56, -width, 14.);
            c.close();
        };
        c.save();
        c.at(2.3 * f, 1.7 * f);
        shape();
        c.rgba(0xa64d21, 0.18 * f);
        c.fill();
        c.restore();
        shape();
        c.grad(0., len, 0xfffbf1, look.fur().light);
        c.fill();
        c.save();
        shape();
        c.clip();
        c.path(-17., 15.);
        c.curve(-7., 30., -7., len - 4., 8., len + 6.);
        c.to(-17., len + 12.);
        c.paint(look.leg());
        c.restore();
        shape();
        c.stroke(LINE, 2.8);
        for (a, b) in [(-8., 5.), (-1., 1.), (8., 4.)] {
            c.path(a, b);
            c.curve(a - 0.5, b + 1., a, b + 3., a + 0.6, b + 4.);
            c.stroke(0xc98665, 1.25);
        }
        c.layer(smooth(f / 0.52), || {
            c.at(-0.4 - 1.8 * press, 1. + press);
            c.scale(1. - 0.12 * press, 1. - 0.08 * press);
            for (u, v) in [(-7.3, 12.), (-0.7, 9.8), (6.2, 10.)] {
                c.ellipse(u, v, 2.55, 3.5, 0xff9d97);
            }
            c.path(-6., 22.);
            c.curve(-6., 17., -1., 15., 2., 17.);
            c.curve(8., 19., 8., 25., 3., 25.);
            c.curve(0., 24., -6., 27., -6., 22.);
            c.paint(0xf99590);
            c.ellipse(-2., 19.4, 1.9, 1., 0xffc1b5);
        });
        c.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw::Canvas, instinct::Language, kitten, motion::Motion};

    fn seated(pose: Pose, gaze: f64, breath: f64) -> (Point, f64) {
        let look = -0.25 * pose.lean;
        let (x, y) = pose.head_offset();
        let head = (
            x + pose.chest_shift() + 6. * look + 2.5 * gaze,
            -104. + y + 1.45 * breath,
        );
        let angle = pose.tilt() + 0.1 * look + 0.035 * breath + 0.048 * gaze;
        (head, angle)
    }
    #[test]
    fn shin_and_thigh_stay_folded_behind_the_upright_foot() {
        let distance = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        for side in [-1., 1.] {
            for gaze in [-1., 0., 1.] {
                for breath in [-1., 1.] {
                    let mut last: Option<HindLeg> = None;
                    for i in 0..=390 {
                        let t = i as f64 / 120.;
                        let pose = Pose::at(t, side);
                        let (head, tilt) = seated(pose, gaze, breath);
                        let leg = HindLeg::solve(pose, head, tilt);
                        let heel = leg.heel;
                        assert!(heel.1 <= -13., "heel {heel:?} at {t}");
                        if pose.lift == 1. {
                            assert!((distance(leg.knee, heel) - HindLeg::SHIN).abs() < 1e-6);
                            assert!(
                                (distance(leg.knee, HindLeg::HIP) - HindLeg::THIGH).abs() < 1e-6
                            );
                            // The visible sole runs up the front of the thigh.
                            // The hip stays behind the knee and the heel stays low.
                            assert!(leg.knee.0 > heel.0 && leg.knee.0 < HindLeg::HIP.0);
                            assert!(leg.knee.1 < heel.1 - 25.);
                            assert!((-40.0..-17.).contains(&heel.1));
                            assert!(
                                (heel.0 - leg.tip.0).abs() < 0.64 * (heel.1 - leg.tip.1)
                                    && (40.0..75.).contains(&(heel.1 - leg.tip.1)),
                                "heel {heel:?}, toe {:?} at {t}",
                                leg.tip
                            );
                        }
                        if let Some(prev) = last {
                            assert!(
                                distance(prev.heel, heel) < 6.,
                                "heel jumped {:?} to {heel:?} at {t}",
                                prev.heel
                            );
                            assert!(distance(prev.tip, leg.tip) < 6.);
                        }
                        last = Some(leg);
                    }
                }
            }
        }
    }

    #[test]
    fn toe_follows_the_tilted_ear_in_two_bouts() {
        for side in [-1., 1.] {
            for rate in [30., 60., 90.] {
                let mut count = 0;
                let mut contact = false;
                let mut pose = Pose::default();
                let mut bouts = 0;
                let mut previous = -1.;
                for i in 0..(3.7 * rate) as usize {
                    let t = i as f64 / rate;
                    pose.ease(Pose::at(t, side), 1. / rate);
                    let (head, angle) = seated(pose, (t * 3.).sin(), (t * 3.).cos());
                    let leg = HindLeg::solve(pose, head, angle);
                    if pose.pressure > 0.65 {
                        // Invert the head transform and check contact in ear space.
                        let (sin, cos) = angle.sin_cos();
                        let (sx, sy) = pose.head_scale();
                        let dx = (leg.side * leg.tip.0 - head.0) / sx;
                        let dy = (leg.tip.1 - head.1) / sy;
                        let x = side * (dx * cos + dy * sin);
                        let y = dy * cos - dx * sin;
                        assert!(
                            (61.0..71.0).contains(&x) && (-20.0..9.).contains(&y),
                            "at {t}s ({x},{y})"
                        );
                        assert!(pose.ear(side) > pose.ear(-side));
                        assert!(leg.heel.1 <= -16. && leg.heel.0 < leg.knee.0);
                        if !contact {
                            if t - previous > 0.3 {
                                bouts += 1;
                            }
                            previous = t;
                            count += 1;
                        }
                    }
                    contact = pose.pressure > 0.65;
                }
                assert_eq!((count, bouts), (7, 2));
                assert!(pose.lift < 0.001 && pose.lean.abs() < 0.001);
            }
        }
    }
    #[test]
    fn chin_lifts_and_far_eye_peeks_before_the_lower_rub() {
        for side in [-1., 1.] {
            let pause = Pose::at(1.54, side);
            assert_eq!(pause.pressure, 0.);
            assert!(pause.eyelid(-side, 1.) < 0.2 && pause.eyelid(side, 1.) == 1.);
            let mut offsets = Vec::new();
            for t in [0.97, 1.905] {
                let pose = Pose::at(t, side);
                let (head, tilt) = seated(pose, 0., 0.);
                assert!(head.1 < -109. && tilt * side > 0.6);
                let leg = HindLeg::solve(pose, head, tilt);
                let (sx, sy) = pose.head_scale();
                let (sin, cos) = (tilt * side).sin_cos();
                let y = (leg.tip.1 - head.1) * cos / sy - (leg.tip.0 - head.0 * side) * sin / sx;
                offsets.push(y);
            }
            assert!(offsets[1] > offsets[0] + 5.);
        }
    }

    #[test]
    fn one_paw_braces_before_the_other_moves() {
        for s in [-1., 1.] {
            let mut pose = Pose::default();
            for frame in 0..220 {
                let time = frame as f64 / 60.;
                pose.ease(Pose::at(time, s), 1. / 60.);
                let far = pose.forepaw(-s);
                let near = pose.forepaw(s);
                assert!(far.1.abs().min(near.1.abs()) < 1e-6);
                if pose.pressure > 0.1 {
                    assert!((far.0 + s * 42.).abs() < 0.001);
                    assert!((near.0 + s * 37.).abs() < 0.001);
                    assert!(far.1.abs().max(near.1.abs()) < 0.001);
                }
            }
            assert!(pose.forepaw(s).0.abs() + pose.forepaw(-s).0.abs() < 0.001);
        }
    }

    #[test]
    fn scratch_stays_within_the_desktop_window() {
        let canvas = Canvas::new(248, 248);
        for side in [-1., 1.] {
            let mut m = Motion::default();
            for frame in 0..100 {
                let t = frame as f64 / 30.;
                m.t = t + 1.45;
                m.cat = Language::scratching(t, side);
                m.gaze = (side * (t * 3.).cos(), 0.);
                canvas.clear();
                kitten::cat(&canvas, 124., 230., 1., &m, frame % 7);
                assert!(canvas.edge_is_clear(), "side {side}, t={t}");
            }
        }
    }

    #[test]
    fn scratch_is_interruptible_and_clears_both_ears() {
        for t in [0.96, 1.54, 1.905] {
            let mut pose = Pose::at(t, 1.);
            assert!(pose.pressure.max(pose.peek) > 0.5);
            for _ in 0..24 {
                pose.ease(Pose::default(), 1. / 60.);
            }
            assert!(
                pose.brace < 0.001 && pose.curl < 0.001 && pose.neck < 0.001 && pose.peek < 0.001
            );
            assert!(pose.lift < 0.001 && pose.ear(1.) < 0.001 && pose.ear(-1.) == 0.);
        }
    }
    #[test]
    #[ignore = "export both ear scratches to NUOMI_FRAMES"]
    fn scratch_clip() {
        let dir = std::env::var("NUOMI_FRAMES").unwrap();
        let mut m = Motion::default();
        let c = Canvas::new(496, 496);
        for frame in 0..240 {
            let side = if frame < 120 { -1. } else { 1. };
            let t = (frame % 120) as f64 / 30. - 0.23;
            for sub in 0..2 {
                m.step(1. / 60., false, false, Some((0., 0.)));
                m.cat
                    .ease(Language::scratching(t + sub as f64 / 60., side), 1. / 60.);
            }
            c.clear();
            kitten::cat(&c, 248., 460., 2., &m, 1);
            assert!(c.edge_is_clear(), "frame {frame}");
            c.png(&format!("{dir}/scratch{frame:03}.png"));
        }
    }
}
