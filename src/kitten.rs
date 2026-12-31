//! Articulated vector kitten. The origin is on the floor, between its front paws.
use crate::{
    appearance::{tint, Appearance, Breed},
    art::{self, Icon},
    draw::*,
    motion::{beat, mix, smooth, Gesture as G, Motion},
};
use std::f64::consts::{PI, TAU};
const CREAM: Color = 0xfffbf1;
const SOFT: Color = 0xf2d6b9;
const COCOA: Color = 0x422731;
const PINK: Color = 0xff948f;

fn eye(c: &Canvas, iris: Color, openness: f64, happy: f64, look: (f64, f64), wide: f64) {
    c.save();
    let lift = 6. * happy - 4. * (1. - happy);
    if openness < 0.12 {
        c.path(-10., 1.);
        c.curve(-6., 1. - lift * 1.5, 6., 1. - lift * 1.5, 10., 1.);
        c.stroke(COCOA, 3.4);
    } else {
        let r = 12.6 + wide;
        let h = (15. + wide) * openness;
        c.oval(0., 0., r, h);
        c.grad(-h, h * 2., 0x382639, iris);
        c.border(COCOA, 2.45);
        c.save();
        c.oval(0., 0., r - 0.6, h - 0.6);
        c.clip();
        c.at(look.0 * 3.3, look.1 * 2.5 - 0.8);
        c.oval(0., 0., 9.6 + wide, 12.5 + wide);
        c.grad(-9., 20., 0x211928, 0x462631);
        c.fill();
        c.ellipse(-4., -6., 4.5, 4.1, WHITE);
        c.dot(4.8, -2., 1.5, 0xfff3cf);
        c.ellipse(3.2, 8.9, 2.7, 1.4, 0xffda86);
        c.restore();
        c.path(-r, -2.);
        c.curve(-r + 1., -h - 3., r - 2., -h - 5., r, -2.);
        c.stroke(COCOA, 1.7);
    }
    c.restore()
}

// The lids meet in a curved smile. Keep the reflections and pupils round
// behind the lids throughout the slow closing and reopening of the eyes.
fn contented_eye(c: &Canvas, iris: Color, shut: f64, gaze: (f64, f64), wide: f64) {
    let open = 1. - smooth(shut);
    let w = 10. + 4. * open;
    let end = 1. - open;
    let corner = mix(6., w, open);
    let lid = || {
        let top = mix(-5., -23., open);
        c.path(-w, end);
        c.curve(-corner, top, corner, top, w, end);
    };
    if open > 0.001 {
        c.save();
        lid();
        let bottom = mix(-5., 23., open);
        c.curve(corner, bottom, -corner, bottom, -w, end);
        c.close();
        c.clip();
        eye(c, iris, 1., 0., gaze, wide);
        c.restore();
    }
    c.layer(smooth((shut - 0.05) / 0.45), || {
        lid();
        c.stroke(COCOA, 3.4);
    });
}

fn face_path(c: &Canvas, breed: Breed, ears: [f64; 2]) {
    let [l, r] = ears;
    if breed == Breed::British {
        c.path(-63., -16.);
        c.curve(-68. - l, -41. + l, -59. - l, -72. + l, -28., -46.);
        c.curve(-12., -53., 12., -53., 28., -46.);
        c.curve(59. + r, -72. + r, 68. + r, -41. + r, 63., -16.);
        c.curve(88., 25., 49., 51., 0., 51.);
        c.curve(-49., 51., -88., 25., -63., -16.);
        c.close();
        return;
    }
    let tip = if breed == Breed::Siamese { 8. } else { 0. };
    let fluff = if breed == Breed::Ragdoll { 6. } else { 0. };
    c.path(-64., -13.);
    c.curve(
        -70. - l,
        -32. + l,
        -69. - l,
        -64. + l,
        -59. - l,
        -68. + l - tip,
    );
    c.curve(-51. - l, -71. + l, -32., -56., -20., -48.);
    c.curve(-8., -52., 9., -52., 20., -48.);
    c.curve(33., -58., 51. + r, -71. + r, 59. + r, -68. + r - tip);
    c.curve(69. + r, -64. + r, 70. + r, -32. + r, 64., -13.);
    c.curve(67., -7., 69., 1., 69., 5.);
    c.to(74. + fluff, 8. - fluff);
    c.to(69., 12.);
    c.to(73. + fluff, 17. + fluff);
    c.curve(65., 42., 33., 48., 0., 48.);
    c.curve(-32., 48., -64., 42., -73. - fluff, 17. + fluff);
    c.to(-69., 12.);
    c.to(-74. - fluff, 8. - fluff);
    c.to(-69., 5.);
    c.curve(-69., 1., -67., -7., -64., -13.);
    c.close();
}

fn paint_fur(c: &Canvas, look: Appearance, ears: [f64; 2], x: f64, y: f64, turn: f64) {
    face_path(c, look.breed, ears);
    let fur = look.fur();
    if look.pointed() {
        c.grad(-67., 80., fur.point, fur.base)
    } else {
        c.grad(-65., 105., fur.light, fur.shadow)
    }
    c.fill();
    c.save();
    face_path(c, look.breed, ears);
    c.clip();
    for (i, d) in [-1., 1.].into_iter().enumerate() {
        let a = ears[i]
            + if look.breed == Breed::British {
                10.
            } else {
                0.
            };
        c.save();
        c.scale(d, 1.);
        // The far ear turns away, while its base stays on the skull.
        let far = (turn * d).max(0.);
        c.at(52., -34.);
        c.scale(1. - 0.32 * far, 1. - 0.1 * far);
        c.at(-52., 34.);
        // Pink ear cartilage and tufts that fold independently on each side.
        c.path(33., -40.);
        c.curve(43., -48., 54. + a, -62. + a, 59. + a, -58. + a);
        c.curve(63. + a, -54. + a, 63. + a, -32. + a, 59., -21.);
        c.curve(51., -28., 42., -36., 33., -40.);
        c.grad(-58. + a, 33., 0xe86560, 0xffb5a3);
        c.fill();
        c.path(42., -34.);
        c.to(47. + a * 0.4, -45. + a);
        c.to(49., -38.);
        c.to(56. + a * 0.5, -41. + a);
        c.to(54., -34.);
        c.to(60., -34.);
        c.to(55., -25.);
        c.paint(0xffe8ce);
        c.path(53., -60. + a);
        c.to(57. + a, -62. + a);
        c.stroke(0xffdf99, 2.7);
        c.restore()
    }
    // Lit forehead, asymmetric blaze and cream, fur-edged muzzle.
    c.oval(0., 3., 66., 52.);
    let (light, shade) = look.body();
    c.grad(-47., 91., light, shade);
    c.fill();
    c.save();
    c.at(x - 8. * turn, y);
    if look.tabby() {
        c.path(-6., -51.);
        c.curve(-6., -20., 6., -22., 6., -52.);
        c.paint(fur.mark);
        for d in [-1., 1.] {
            c.save();
            c.scale(d, 1.);
            c.path(13., -52.);
            c.curve(9., -25., 20., -25., 25., -49.);
            c.paint(fur.mark);
            // Temple markings stay at the temples as the blaze turns.
            c.save();
            c.at(-d * (x - 12. * turn), 0.);
            c.path(66., -21.);
            c.curve(46., -15., 45., -7., 69., -12.);
            c.paint(fur.mark);
            c.path(71., -6.);
            c.curve(50., -5., 49., 4., 72., 3.);
            c.paint(fur.mark);
            c.restore();
            c.path(32., -38.);
            c.curve(36., -37., 40., -34., 43., -31.);
            c.stroke(tint(fur.light, WHITE, 0.48), 3.);
            c.restore();
        }
    } else if look.pointed() {
        // The mask is attached to the moving face, not the ear silhouette.
        c.path(-58., -10.);
        c.curve(-42., -42., -16., -27., 0., -36.);
        c.curve(16., -27., 42., -42., 58., -10.);
        c.curve(65., 12., 29., 38., 0., 38.);
        c.curve(-29., 38., -65., 12., -58., -10.);
        c.grad(-34., 61., fur.base, fur.point);
        c.fill();
    }
    c.at(8. * turn, 0.);
    if look.breed == Breed::Ragdoll {
        c.path(-87., 18.);
        c.curve(-21., 31., -15., -27., 0., -33.);
        c.curve(15., -27., 21., 31., 87., 18.);
    } else if !look.tabby() {
        c.path(-86., 34.);
        c.curve(-33., 49., -23., 0., 0., 4.);
        c.curve(23., 0., 33., 49., 86., 34.);
    } else {
        c.path(-96., 9.);
        c.to(-57., 12.);
        c.to(-60., 7.);
        c.curve(-37., 22., -20., 8., -13., -6.);
        c.curve(-4., -25., 4., -22., 13., -6.);
        c.curve(22., 11., 43., 19., 60., 7.);
        c.to(56., 13.);
        c.to(90., 8.);
    }
    c.to(92., 62.);
    c.to(-95., 62.);
    c.close();
    c.grad(3., 43., WHITE, 0xffefd9);
    c.fill();
    c.restore();
    c.path(-73., 15.);
    c.curve(-52., 55., 51., 52., 75., 16.);
    c.to(79., 55.);
    c.to(-85., 55.);
    c.rgba(0xda9958, 0.23);
    c.fill();
    c.restore();
    face_path(c, look.breed, ears);
    c.stroke(LINE, 3.25);
}

struct Expression {
    yaw: f64,
    joy: f64,
    yawn: f64,
    nuzzle: f64,
    open: f64,
    chew: f64,
    wow: f64,
    slow_blink: bool,
}
fn head(c: &Canvas, m: &Motion, hat: usize, e: Expression) {
    let t = m.t;
    // Project a three-quarter view. One turn drives both orbital sockets,
    // muzzle, coat markings and whiskers, including on the way back to a sit.
    let turn = (m.heading.head - 0.36 * m.cat.scratch.lean).clamp(-1., 1.);
    let side = turn.abs();
    let twitch = |q: f64| 7. * beat(q, 0., 0.105, 0.13, 0.42) + 3. * beat(q, 0.39, 0.5, 0.52, 0.75);
    let droop = 12. * m.cat.warn - m.cat.listen * 2.
        + m.cat.loaf * 3.
        + m.rest.max(m.cat.nap) * 5.5
        + 3. * e.joy
        + 2. * e.yawn
        + m.run * 5.
        + m.air * 3.
        + m.heading.low * 2.;
    let turn_ear = 4. * (m.heading.head - m.heading.shoulders);
    let ears = [
        droop
            + turn_ear.max(0.)
            + m.cat.scratch.ear(-1.)
            + 4. * m.cat.listen * (m.cat.look + 1.)
            + twitch((t + 4.) % 7.8),
        droop
            + (-turn_ear).max(0.)
            + m.cat.scratch.ear(1.)
            + 4. * m.cat.listen * (1. - m.cat.look)
            + twitch((t + 1.) % 10.4),
    ];
    let muzzle = 27.5 * turn + 10. * e.yaw;
    let iris = match m.look.breed {
        Breed::Siamese | Breed::Ragdoll => 0x62cdf9,
        Breed::British => 0xffba47,
        Breed::Tabby => 0xcf8143,
    };
    if m.look.breed == Breed::Siamese {
        c.scale(0.92, 1.);
    }
    paint_fur(c, m.look, ears, muzzle, -7. * m.cat.scratch.lift, turn);
    c.save();
    // The eyes and muzzle tip upward together as the neck extends.
    c.at(0., -9. * m.cat.scratch.lift);
    let brow = 1.8 * e.wow;
    let blink = |q: f64| beat(q, 0., 0.082, 0.117, 0.23);
    let alert = m.heading.low.max(m.run).max(m.pivot);
    let idle_blink = blink((t + 2.5) % 4.8).max(blink((t + 2.13) % 14.4));
    let closed = (idle_blink * (1. - smooth(alert)))
        .max(m.rest)
        .max(m.cat.nap)
        .max(m.cat.blink)
        .max(0.34 * m.cat.warn)
        .max(e.joy)
        .max(e.yawn)
        .max(m.perch * beat(t % 7., 2., 2.7, 4.6, 5.4));
    for d in [-1., 1.] {
        c.save();
        c.scale(d, 1.);
        let leading = (turn * d).max(0.);
        let orbit = 30. - 4. * side + d * (21. * turn + 7. * e.yaw);
        let cheek = 45. + d * (11.5 * turn + 5. * e.yaw);
        c.save();
        c.at(cheek, 19.);
        c.scale(1. - leading * 0.41, 1. - leading * 0.15);
        c.at(-cheek, -19.);
        c.ellipse(cheek, 19., 10.2, 5.25, 0xffb5a1);
        for dx in [-4., 0., 4.] {
            c.line(
                cheek + dx + 0.8,
                17.2,
                cheek + dx - 0.6,
                20.1,
                0xf68a82,
                1.45,
            )
        }
        c.restore();
        c.save();
        c.at(orbit, -brow);
        c.scale(1. - 0.26 * leading, 1.);
        c.path(-7., -14.);
        c.curve(-5., -17., 0., -18., 2., -17.);
        c.stroke(m.look.fur().point, 2.4);
        c.restore();
        let root = 59. + d * (turn * 10. + 4. * e.yaw) - 5. * side;
        let tip = root + 18. + 1.5 * leading;
        c.line(root, 13., tip, 10. + e.nuzzle, LINE, 2.);
        c.line(root - 2., 19., tip - 2., 22. + e.nuzzle, LINE, 2.);
        c.restore();
        {
            c.start(orbit * d, 3. - 1.2 * e.joy - leading * 1.5, 1.);
            c.scale(1. - 0.26 * leading, 1. - 0.08 * leading);
            let mut gaze = m.gaze;
            gaze.0 = mix(gaze.0, m.heading.eyes, 0.78 * m.standing());
            gaze.0 = mix(gaze.0, m.cat.look, m.cat.look.abs());
            gaze.1 -= 0.65 * m.cat.ask;
            if m.cat.scratch.brace > 0.05 {
                contented_eye(c, iris, m.cat.scratch.eyelid(d, closed), gaze, e.wow * 1.5);
            } else if e.slow_blink && closed > 0.001 {
                contented_eye(c, iris, closed, gaze, e.wow * 1.5);
            } else {
                eye(
                    c,
                    iris,
                    1. - smooth(closed),
                    e.joy.max(m.cat.blink * (1. - m.cat.nap)),
                    gaze,
                    e.wow * 1.5,
                );
            }
            c.restore();
        }
    }
    c.save();
    c.at(muzzle, 0.9 * m.gaze.1);
    c.scale(1. - 0.16 * side, 1.);
    let open = (e.open + e.yawn + e.chew).clamp(0., 1.);
    if open > 0.05 {
        let h = 2. + 8.5 * open + 3. * e.yawn;
        c.oval(0., 19. + h * 0.48, 5. + 3. * open, h * 0.82);
        c.outlined(0x853a45, COCOA, 2.);
        c.ellipse(0., 19. + h * 0.93, 4. + open, h * 0.32, 0xff999a)
    }
    if m.cat.lick > 0.04 {
        c.start(4., 18., m.cat.lick);
        c.rotate(if m.cat.wash > 0.5 { -0.48 } else { 2.45 });
        c.path(-5., 0.);
        c.curve(-6., 17., 7., 17., 5., 0.);
        c.outlined(0xff918b, 0x904a4c, 1.8);
        c.line(0., 3., 0., 7., 0xe06069, 1.3);
        c.restore();
    }
    c.path(-11., 15.7);
    c.curve(-10., 22., -2., 22., 0., 15.);
    c.curve(2., 22., 10., 22., 11., 15.7);
    c.stroke(LINE, 2.65);
    c.path(-4.6, 10.);
    c.curve(-4.7, 7., 4.7, 7., 4.6, 10.);
    c.curve(4.3, 12., 1.2, 14., 0., 14.);
    c.curve(-1.1, 14., -4.6, 12., -4.6, 10.);
    c.outlined(0xf6877c, 0x743d3f, 1.8);
    c.ellipse(-1.3, 9.5, 1.5, 0.7, 0xffd6bd);
    c.restore();
    c.restore();
    if hat == 2 {
        art::accessory(c, hat, -39., -38., 0.92, t)
    } else {
        art::accessory(c, hat, turn * 11., -49., 0.94, t * 2.4 + m.swing)
    }
}

/// A face-only crop remains readable at panel and notification-area sizes.
pub fn avatar(size: i32) -> Canvas {
    let c = Canvas::new(size, size);
    let z = size as f64;
    portrait(&c, z * 0.5, z * 0.55, z / 160., Appearance::default(), 1);
    c
}
pub fn portrait(c: &Canvas, x: f64, y: f64, z: f64, look: Appearance, hat: usize) {
    let mut m = Motion::default();
    m.look = look;
    c.start(x, y, z);
    head(
        c,
        &m,
        hat,
        Expression {
            yaw: 0.,
            joy: 0.,
            yawn: 0.,
            nuzzle: 0.,
            open: 0.,
            chew: 0.,
            wow: 0.,
            slow_blink: false,
        },
    );
    c.restore();
}

// The curved stripe boundaries follow the tail as it swings.
fn tail(c: &Canvas, m: &Motion, body: f64, raised: f64, hip_y: f64, length: f64, clock: f64) {
    let t = m.t;
    let w = m.standing();
    let h = m.held;
    let swish = (t * 2.05).sin() * 0.64 + (t * 3.78).sin() * 0.28;
    let whip = m.cat.warn * (t * 18.).sin();
    // Let the base follow the pelvis. A small, delayed counter-swing
    // balances the hind leg as it clears the ground.
    let counter = (m.stride - 1.05).sin() * m.travel * w * (1. - m.air) * (1. - m.run);
    let bend = (t * 2.05 - 0.92).sin() + counter * 0.47;
    let scratch = m.cat.scratch;
    let d = m.tail_root();
    let trailing = mix(d, m.tail_side, 0.9);
    let sweep = 1. - trailing * trailing;
    let hunting = m.heading.low.max(m.pounce);
    let speed = (m.run * w).max(m.air);
    let low = m.tail_low;
    let x0 = body + (32. + 12. * w + length * 0.5) * d;
    let y0 = mix(-24. - 34. * h, hip_y - 4., w);
    let x1 = body + (82. - 17. * w) * d;
    let y1 = mix(-1. - 29. * h, y0 - 6. - 11. * speed + 14. * hunting, w);
    let x2 = (105. - 20. * w + swish * 5.) * mix(d, trailing, 0.32);
    let y2 = mix(-33. - 18. * h, y0 - 10. + 12. * hunting - 2.6 * counter, w);
    // The tip trails the hips and flicks while the kitten is stalking.
    let flick = hunting * ((t * 12.).sin() * 4. + 6. * (t * 7.).sin());
    let lag = m.tail_lag;
    let tip_x = mix(
        (78. + 14. * bend + whip * 28. + 13. * m.cat.upright).clamp(29., 106.),
        (89. + 7. * bend + 32. * low + 5. * lag + 2. * m.wiggle).min(125.),
        w,
    ) * trailing;
    // A low tail can still span most of the canvas as the body turns.
    let limit = (109. - crate::stride::shift(m) * tip_x.signum()) / crate::stride::width(m.walk);
    let tip_x = tip_x.clamp(-limit, limit);
    let tip_y = mix(
        -69. + 12. * swish - 16. * raised - 57. * m.cat.upright + whip * 17.,
        -133. - 24. * m.cat.upright
            + 14. * swish
            + 62. * low
            + 13. * hunting
            + 17. * lag
            + flick
            + 9. * m.load,
        w,
    );
    // Foreshorten a tail passing behind the spine. It should disappear
    // behind the shoulders instead of poking up between the ears.
    let tip_y = mix(tip_y, -86. + 20. * low, sweep * sweep);
    let mid_x = (89. + 6. * swish + w * (low * 13. - 3.)) * mix(d, trailing, 0.55);
    let mid_y = mix(
        -42. - 5. * h - 24. * m.cat.upright + 7. * whip,
        -89. + 21. * low + 19. * hunting + 9. * lag + 13. * sweep,
        w,
    );
    let flat = smooth(scratch.lean.abs());
    let mut points = [(0., 0., 0.); 49];
    for (i, pt) in points.iter_mut().enumerate() {
        let q = i as f64 / 48.;
        let cubic = |a: f64, b: f64, c: f64, d: f64, u: f64| {
            let v = 1. - u;
            a * v * v * v + 3. * b * u * v * v + 3. * c * u * u * v + d * u * u * u
        };
        let u = q / 0.62;
        let v = (q - 0.62) / 0.38;
        let (x, y) = if u <= 1. {
            (cubic(x0, x1, x2, mid_x, u), cubic(y0, y1, y2, mid_y, u))
        } else {
            (
                cubic(
                    mid_x,
                    mid_x + 3. * d,
                    tip_x - (19. - 13. * low) * trailing,
                    tip_x,
                    v,
                ),
                cubic(
                    mid_y,
                    mid_y - 18. + low * 12.,
                    tip_y - 1. - 7. * low,
                    tip_y,
                    v,
                ),
            )
        };
        // Settle the tail on the floor behind the supporting hip.
        let tx = scratch.lean.signum() * (31. + 81. * q);
        let ty =
            -14. - 13. * (1. - q).powi(3) - (11. + swish * 8. + 9. * scratch.flick) * q.powi(6);
        // Once perched on the clock the tail falls over the right corner.
        // Keep its root anchored and delay the swing towards the tip.
        let (mut x, mut y) = (mix(x, tx, flat), mix(y, ty, flat));
        if clock > 0. {
            let u = (q - 0.57).max(0.) / 0.43;
            let curl = beat(t % 11., 3.2, 3.65, 3.76, 4.66);
            let sway = (t * 1.62 - 1.7 * q).sin() * 5. + 9. * curl;
            let end = 119. + sway * 0.58;
            let (cx, cy) = if q < 0.57 {
                let v = q / 0.57;
                (
                    cubic(52., 100., 118., 120., v),
                    cubic(-32., -46., -27., 8., v),
                )
            } else {
                (
                    cubic(120., 122., end + 3., end - 7., u),
                    cubic(8., 34., 57., 62. - 5. * curl, u),
                )
            };
            x = mix(x, cx, clock);
            y = mix(y, cy, clock);
        }
        *pt = (
            x,
            y,
            10.8 + (if m.look.breed == Breed::Ragdoll {
                6.5
            } else {
                3.
            }) * (q * PI).sin()
                - 1.3 * q
                - 1.9 * low
                - 2.6 * flat,
        );
    }
    // Resample by arc length. Otherwise the bands slide and bunch up
    // when the same Bezier curve uncurls on the way into a sprint.
    let mut distances = [0.; 49];
    for i in 1..points.len() {
        let (x, y, _) = points[i - 1];
        distances[i] = distances[i - 1] + (points[i].0 - x).hypot(points[i].1 - y);
    }
    let mut index = 1;
    let even: [(f64, f64, f64); 49] = std::array::from_fn(|i| {
        let distance = distances[48] * i as f64 / 48.;
        while index < 48 && distances[index] < distance {
            index += 1
        }
        let q = (distance - distances[index - 1])
            / (distances[index] - distances[index - 1]).max(0.0001);
        let (x, y, _) = points[index - 1];
        (
            mix(x, points[index].0, q),
            mix(y, points[index].1, q),
            points[i].2,
        )
    });
    // Trace the two edges at the original varying radii. Round the ends
    // of each stripe along the local tangent. This replaces 98 overlapping
    // circles with one silhouette and eight smoothly tapered bands.
    let normals: [(f64, f64); 49] = std::array::from_fn(|i| {
        let (x, y, _) = even[i.saturating_sub(1)];
        let (u, v, _) = even[(i + 1).min(48)];
        let len = (u - x).hypot(v - y).max(1e-8);
        ((v - y) / len, (x - u) / len)
    });
    let band = |start: usize, end: usize, extra: f64, color| {
        let edge = |i: usize, side: f64| {
            let (x, y, r) = even[i];
            let (dx, dy) = normals[i];
            (x + dx * (r + extra) * side, y + dy * (r + extra) * side)
        };
        let cap = |i: usize, side: f64| {
            let (x, y, r) = even[i];
            let (dx, dy) = normals[i];
            let a = (side * dy).atan2(side * dx);
            c.append_arc(x, y, r + extra, a, a + PI);
        };
        let (x, y) = edge(start, 1.);
        c.path(x, y);
        for i in start + 1..end {
            let (x, y) = edge(i, 1.);
            c.to(x, y);
        }
        cap(end, 1.);
        for i in (start + 1..end).rev() {
            let (x, y) = edge(i, -1.);
            c.to(x, y);
        }
        cap(start, -1.);
        c.close();
        c.paint(color);
        // Tight curls can turn through a large angle between adjacent
        // normals. Round only those corners to avoid bevels at the tip.
        for i in start..=end {
            let (dx, dy) = normals[i];
            let sharp = |(u, v): (f64, f64)| dx * u + dy * v < 0.974;
            if (i > 0 && sharp(normals[i - 1])) || (i < 48 && sharp(normals[i + 1])) {
                let (x, y, r) = even[i];
                c.dot(x, y, r + extra, color);
            }
        }
    };
    band(0, 48, 3., LINE);
    let fur = m.look.fur();
    if !m.look.tabby() {
        band(
            0,
            48,
            0.,
            if m.look.pointed() { fur.mark } else { fur.base },
        );
        if m.look.pointed() {
            // Layer bands along the arc so the point darkens toward the tip,
            // even while the tail is folded around the paws.
            for (start, end, tone) in [(20, 33, 0.28), (27, 42, 0.55), (36, 48, 0.9)] {
                band(start, end, 0., tint(fur.mark, fur.point, tone));
            }
        }
        return;
    }
    let mut start = 0;
    for end in [9, 13, 21, 25, 32, 36, 39, 48] {
        let color = match end {
            13 | 25 | 36 => fur.mark,
            48 => CREAM,
            _ => fur.base,
        };
        band(start, end, 0., color);
        start = end + 1;
    }
}

fn mitten(c: &Canvas, x: f64, y: f64, r: f64, angle: f64, beans: f64) {
    c.start(x, y, r);
    c.rotate(angle);
    c.path(-14., 1.);
    c.curve(-15., -11., -6., -14., 0., -13.);
    c.curve(10., -14., 15., -6., 14., 3.);
    c.curve(13., 13., -13., 14., -14., 1.);
    c.grad(-8., 20., WHITE, 0xffebd2);
    c.border(LINE, 2.75);
    if beans > 0.12 {
        c.start(0., -1., beans);
        c.ellipse(0., 3., 5.8, 4.3, PINK);
        for (a, b) in [(-7., -3.), (0., -6.), (7., -3.)] {
            c.ellipse(a, b, 2.5, 3., 0xff9d99)
        }
        c.restore()
    } else {
        for a in [-4.4, 4.4] {
            c.path(a, 4.);
            c.to(a * 1.15, 8.3);
            c.stroke(0xc79270, 1.6)
        }
    }
    c.restore()
}

// The far hind foot turns into profile as the kitten sits on its hip.
// Extend the instep while keeping the toe seams and outline the same size.
fn resting_foot(c: &Canvas, turn: f64) {
    let w = 14. + 13. * turn;
    c.path(-w, 1.);
    c.curve(-w - 1., -11., -w + 8., -14., 0., -13.);
    c.curve(w - 4., -14., w + 1., -6., w, 3.);
    c.curve(w - 1., 13., 1. - w, 14., -w, 1.);
    c.grad(-8., 20., CREAM, 0xffe3c0);
    c.border(LINE, 2.75);
    for x in [-4.4, 4.4] {
        let toe = x - 11. * turn;
        c.line(toe, 4., toe + 0.15 * x, 8.3, 0xc79270, 1.6);
    }
}

// Tabby coat on the extended forelegs, with a scalloped white cuff.
fn foreleg_coat(
    c: &Canvas,
    look: Appearance,
    root: (f64, f64),
    elbow: (f64, f64),
    wrist: (f64, f64),
    side: f64,
) {
    c.save();
    let fur = look.fur();
    let (rx, ry) = root;
    let (ex, ey) = elbow;
    let (wx, wy) = wrist;
    c.path(rx, ry);
    c.curve(rx, ry + 7., ex, ey, ex, ey);
    c.curve(ex, ey, wx, wy, wx, wy);
    c.stroke(look.leg(), 22.);
    c.path(rx - 11., ry);
    c.curve(rx - 11., ry - 14., rx + 11., ry - 14., rx + 11., ry);
    c.curve(rx + 11., ry + 9., ex + 11., ey - 7., ex + 11., ey);
    c.curve(ex + 11., ey + 4., wx + 14., wy - 3., wx + 11., wy + 2.);
    c.curve(wx + 6., wy + 5., wx, wy - 3., wx - 10., wy + 1.);
    c.curve(wx - 11., wy - 4., ex - 11., ey + 6., ex - 11., ey);
    c.curve(ex - 11., ey - 7., rx - 11., ry + 9., rx - 11., ry);
    c.close();
    c.clip();
    c.round(ex - 45., ry - 15., 90., wy - ry + 30., 0.);
    c.grad(ry, wy - ry, fur.shadow, look.leg());
    c.fill();
    c.at(ex, ey);
    c.scale(side, 1.);
    if look.tabby() {
        for (a, b) in [(12., -10.), (10., 2.)] {
            c.path(a + 5., b);
            c.curve(a - 18., b + 1., a - 18., b + 7., a + 4., b + 6.);
            c.paint(fur.mark);
        }
    }
    c.restore();
}

fn bell(c: &Canvas, x: f64, y: f64, angle: f64) {
    c.start(x, y, 1.);
    c.rotate(angle);
    c.oval(0., 8., 9.4, 9.4);
    c.grad(-1., 19., 0xffec85, 0xf5a229);
    c.border(LINE, 2.2);
    c.round(-9.5, 5., 19., 3.1, 1.6);
    c.outlined(0xffdb51, 0xaa5c25, 1.1);
    c.dot(0., 11.6, 2.2, LINE);
    c.line(0., 12., 0., 17., LINE, 1.7);
    c.ellipse(-3., 2., 2., 1., WHITE);
    c.restore()
}

fn leg(
    c: &Canvas,
    look: Appearance,
    root: (f64, f64),
    tip: (f64, f64),
    width: f64,
    far: bool,
    cream: bool,
) {
    let (x, y) = root;
    let (u, v) = tip;
    let path = || {
        c.path(x, y);
        c.curve(x, y + (v - y) * 0.47, u, v - (v - y) * 0.34, u, v)
    };
    path();
    c.stroke(LINE, width + 5.6);
    path();
    c.stroke(
        match (cream, far) {
            (true, false) => CREAM,
            (true, true) => SOFT,
            (false, true) => look.fur().shadow,
            _ => look.leg(),
        },
        width,
    );
}

fn moving_legs(m: &Motion, hip_y: f64, shoulder_y: f64, length: f64) -> [crate::stride::Limb; 4] {
    let d = m.facing.signum();
    let w = m.walk;
    // Render back pair first. The ground plane has a small depth offset.
    std::array::from_fn(|i| {
        let front = i % 2 == 1;
        let near = i >= 2;
        let offset = if near { 1. } else { -1. };
        let s = crate::stride::step(m, front, near);
        let socket = if front { 31. } else { -38. };
        // Stepping out of a sit, the outside rear paw stays behind
        // the pelvis. The opposite forepaw swings forward first.
        let start = if front { offset } else { -offset };
        let rotate = crate::stride::rotation(w, front);
        let root_x = mix(
            start * if front { 21. } else { 36. },
            socket
                + offset * 3.
                + if front {
                    length
                } else {
                    -length + m.wiggle * 3.
                }
                + s.reach * if front { 0.24 } else { 0.145 },
            rotate,
        );
        let roll = rotate * m.travel * (1. - m.air) * (1. - m.crouch);
        let root_y = if front { shoulder_y } else { hip_y }
            - roll * s.lift * if front { 0.20 } else { 0.12 };
        let pad = m
            .pads
            .map_or_else(|| crate::stride::target(m, i, s), |pads| pads[i]);
        // Invert the very same transform used by cat() below.
        let toe_x = (pad.x - crate::stride::shift(m)) / crate::stride::width(w);
        crate::stride::Limb {
            root: (root_x * d, root_y),
            toe: (toe_x, pad.y),
            front,
            near,
            // The toes only roll after the pad has started to lift,
            // even when the other three limbs have begun to turn.
            curl: s.curl * w * smooth(pad.free / 0.02),
        }
    })
}
// Head motion relative to the shoulder girdle. At a walk the chin rises
// slightly after weight transfer. At speed the neck reaches forward to
// absorb spinal flexion. A stalking cat holds the sight line nearly level.
fn neck(m: &Motion, spine: &crate::stride::Spine) -> (f64, f64, f64) {
    let h = m.heading;
    let stand = m.standing();
    let low = h.low;
    let run = m.run * stand * (1. - low);
    let walk = (1. - m.run) * (1. - low) * m.travel * (1. - m.air);
    let step = (2. * m.stride - 1.15).cos();
    let reach = 20. + 2. * run + 2.5 * low + 0.85 * step * walk;
    let x = h.head * reach + h.shoulders * (4. + 1.8 * m.load - 0.36 * spine.length);
    let y = 11. * stand
        + 4.6 * run
        + 19.5 * low
        + 9. * m.pitch
        + (1. - 0.84 * low) * (0.23 * spine.bob + 0.18 * spine.shoulder)
        + 0.82 * step * walk
        + 1.35 * spine.arch * run
        + 1.9 * m.gaze.1 * stand
        + 2.8 * m.pivot * (1. - m.walk);
    let pitch = h.head
        * (-0.033
            + 0.015 * step * walk
            + run * (0.073 + 0.027 * spine.arch)
            + 0.018 * low
            + 0.105 * m.pitch
            + 0.05 * m.slope
            + 0.073 * m.gaze.1
            + 0.18 * m.sniff);
    (x, y, pitch)
}

pub fn cat(c: &Canvas, x: f64, y: f64, z: f64, m: &Motion, hat: usize) {
    posed_cat(c, x, y, z, m, hat, (0., 0.))
}

pub(crate) fn posed_cat(
    c: &Canvas,
    x: f64,
    y: f64,
    z: f64,
    m: &Motion,
    hat: usize,
    (clock, alert): (f64, f64),
) {
    let t = m.t;
    let w = m.walk;
    let stand = m.standing();
    let shoulders = m.heading.shoulders;
    let hips = m.heading.hips;
    let ledge = m.perch.max(clock);
    let body = m.cat;
    let loaf = body.loaf;
    let knead = body.knead;
    let press = body.press;
    let nuzzle = body.bunt;
    let crouch = m.crouch.max(0.77 * m.sniff).max(m.heading.low * 0.88);
    let q = m.progress(G::Leap);
    let rub = m.progress(G::Rub);
    let wave = m.progress(G::Wave);
    let groom = m.progress(G::Groom);
    let bath = m.progress(G::Bath);
    let snack = m.progress(G::Snack);
    let toy = m.progress(G::Yarn);
    let pet = beat(rub, 0., 0.17, 0.65, 1.);
    let yawn = beat(m.progress(G::Yawn), 0.1, 0.43, 0.58, 0.8).max(body.yawn);
    let stretch = beat(m.progress(G::Stretch), 0., 0.35, 0.67, 1.).max(body.stretch);
    let cheer = beat(m.progress(G::Celebrate), 0., 0.14, 0.66, 1.);
    let brace = beat(wave, 0., 0.14, 0.79, 1.);
    let paw = beat(wave, 0.08, 0.26, 0.72, 0.93).max(cheer);
    let clean = beat(groom, 0., 0.22, 0.81, 1.);
    let bath_time = beat(bath, 0., 0.15, 0.8, 1.);
    let chomp = beat(snack, 0., 0.26, 0.84, 1.);
    let bite = chomp * (0.5 - 0.5 * (snack * TAU * 5.).cos());
    let rest = smooth(m.rest.max(body.nap));
    let fold = (rest + loaf * 0.69)
        .min(1.)
        .max(0.68 * stretch)
        .max(0.46 * chomp)
        .max(ledge * 0.87)
        .max(clock);
    let h = m.held;
    let breath = (t * if rest > 0.5 { 1.65 } else { 2.65 }).sin();
    let flyer = |q: f64, start: f64, stop: f64| {
        let u = ((q - start) / (stop - start)).clamp(0., 1.);
        4. * u * (1. - u)
    };
    let leap = flyer(q, 0.19, 0.71)
        .max(0.6 * flyer(toy, 0.12, 0.44))
        .max(0.43 * flyer(toy, 0.53, 0.81));
    let squash = beat(q, 0., 0.1, 0.12, 0.22) + beat(q, 0.71, 0.78, 0.8, 0.96)
        - 0.12 * beat(q, 0.92, 0.95, 0.96, 1.)
        + m.landing;
    let tuck_front = beat(q, 0.135, 0.32, 0.43, 0.68).max(0.74 * leap);
    let tuck_hind = beat(q, 0.23, 0.46, 0.58, 0.77);
    let spine = crate::stride::spine(m);
    let (reach, height, pitch) = neck(m, &spine);
    let bounce = spine.bob;
    let swaying = m.swing * h;
    let lift = (if hat == 6 { 27. } else { 35. }) * leap + 12. * h;
    let pose = body.scratch;
    let lean = pose.lean;
    let tilt = pose.tilt() + 0.14 * body.peek - 0.055 * paw
        + 0.065 * body.ready
        + 0.09 * pet * (rub * TAU).sin()
        + 0.075 * clean
        + 0.1 * body.wash
        + 0.12 * body.wipe
        - 0.23 * nuzzle
        + 0.068 * press
        + 0.1 * body.look
        + 0.06 * yawn
        + (1. - stand) * (0.035 * breath + 0.048 * m.gaze.0)
        + pitch
        - 0.19 * rest
        + 0.1 * swaying
        - 0.045 * ledge
        - clock * (0.058 - 0.075 * alert)
        + 0.065 * m.sniff * (1. - w);
    let chest = (26. + spine.length * 0.47) * shoulders - 20. * fold - 9. * stretch
        + 4. * press
        + 6. * nuzzle
        + pose.chest_shift();
    let bx = -4. * (brace.max(cheer) + body.ready)
        + 1.8 * pet * (rub * TAU - 0.46).sin()
        + 13. * lean
        + (-4. + 1.55 * m.wiggle) * hips
        + 22. * fold
        + 11. * clock
        - 10. * swaying
        + 2.8 * press;
    let (scratch_x, scratch_y) = pose.head_offset();
    let hx = chest - 11. * clock - 5. * paw + 5. * body.ready + 10. * body.peek + scratch_x + reach
        - 4. * fold
        + (2.5 - 1.7 * stand) * m.gaze.0
        + 19. * nuzzle
        + 6. * body.look
        + 5. * body.wash
        + clean * 4.
        + pet * (rub * TAU).sin() * 7.;
    let hy = -104. + clock * (7. - (if hat == 6 { 6. } else { 11. }) * alert) - 9. * body.chin
        + 11. * body.peek.abs()
        + scratch_y
        + 5. * body.ready.abs()
        + 7. * body.reach.abs()
        - 3. * paw
        + 49. * fold
        - 12. * h
        + height
        + 10. * knead
        + 3. * press.abs()
        + body.sniff * 11.
        - 8. * body.ask
        - 3. * body.mouth
        + body.wash * 11.
        - body.wipe * 7.
        + 2. * nuzzle.abs()
        + (13. - 5. * m.impact) * squash
        + breath * (1.45 - 1.04 * stand)
        - 4. * yawn
        + 4. * pet
        + 7. * bite
        + 13. * m.sniff;
    c.start(x, y, z);
    // Leave room behind the hips for a horizontal tail at a gallop.
    c.at(crate::stride::shift(m), 0.);
    c.scale(crate::stride::width(w), 1.);
    // Soft contact shadow has no click area.
    if h < 0.8 && m.air < 0.9 {
        for j in 0..4 {
            c.oval(
                3.,
                -1.,
                75. + 11. * pose.brace - j as f64 * 6. + fold * 8. - leap * 12.,
                10. - j as f64 * 1.8,
            );
            c.rgba(
                0x442229,
                0.054 * (1. - clock) * (1. - m.air) * (1. - h) * (1. - leap * 0.74),
            );
            c.fill()
        }
    }
    c.at(0., -lift);
    let hip_y = -42. - 17. * m.pivot * (1. - w) - 4. * m.rear_lift() + 3.5 * m.load * w
        - h * 13.
        - w * 20.
        - stretch * 14.
        + squash * 6.
        + bounce
        + spine.hip
        - m.pitch * 10.
        + 6. * crouch
        + 6. * m.heading.low
        - m.wiggle.abs() * 2.;
    let shoulder_y = -58. - 4. * m.load * w
        + 4. * m.impact * squash
        + bounce
        + spine.shoulder
        + 16. * crouch
        + 11. * m.pitch
        + 6. * squash;
    let tail_lift = pet + cheer + stretch;
    let wrap = (rest + loaf).min(1.) * (1. - clock);
    if wrap < 0.96 {
        // As the cat curls up the tail settles behind the rump.
        c.start(bx, -28., 1. - wrap);
        c.at(-bx, 28.);
        tail(c, m, bx, tail_lift, hip_y, spine.length, clock);
        c.restore()
    }
    let legs = moving_legs(m, hip_y, shoulder_y, spine.length);
    let stepping = stand > 0.001 && rest < 0.25 && h < 0.35;
    let lifted_hind = (!stepping && pose.lift > 0.001 && h < 0.2)
        .then(|| crate::scratch::HindLeg::solve(pose, (hx, hy), tilt));
    if stepping {
        for limb in &legs[..2] {
            limb.draw(c, m, true);
            limb.draw(c, m, false)
        }
        if w < 0.63 {
            legs[2].draw(c, m, true);
            legs[2].draw(c, m, false);
        }
    } else if clock < 0.92 {
        for s in [-1., 1.] {
            let hip = bx + s * (36. - h * 17.);
            let u = hip + s * (5. + h * 2. - 9. * wrap + 9. * tuck_hind) - swaying * 13.;
            let v = -12. - 13. * clock - h * 3. - 18. * wrap - tuck_hind * (15. + s * 2.)
                + h * s * 4. * (t * 5.).sin();
            let far = (-s * lean).max(0.);
            // The far hind foot slips under the haunch while unweighted.
            let roll = smooth(far);
            let u = u - 13. * lean - 68. * s * roll;
            let v = v - 7. * (PI * roll).sin();
            if let Some(hind) = lifted_hind.as_ref().filter(|leg| leg.side() == s) {
                hind.behind_body(c, m.look);
            } else {
                leg(
                    c,
                    m.look,
                    (hip, hip_y + 4.),
                    (u, v - 4.),
                    25. - w * 5.,
                    false,
                    false,
                );
                if far > 0.001 {
                    c.start(u, v + 1.4 * far, 1.04);
                    c.scale(-s, 1.);
                    c.rotate(-0.13 * (1. - far));
                    resting_foot(c, far);
                    c.restore();
                } else {
                    mitten(
                        c,
                        u,
                        v,
                        1.04 - w * 0.18,
                        s * 0.13 + h * 0.25,
                        smooth(h + 0.34 * tuck_hind),
                    );
                }
            }
        }
    }
    if clock > 0.01 {
        c.layer(clock, || {
            c.oval(-23., -12., 37., 14.);
            c.outlined(CREAM, LINE, 2.5);
        });
    }
    let torso_frame = || {
        c.save();
        c.at(
            bx,
            hip_y + (9.6 - 0.65 * breath) * clock - 20. * lean.abs()
                + 5. * wrap
                + 0.45 * stand * (shoulder_y - hip_y),
        );
        c.rotate(mix(hips, shoulders, 0.5) * (shoulder_y - hip_y) / 85.);
        c.scale(
            1. + 0.21 * w + 0.17 * fold + 0.15 * clock - 0.21 * h + 0.015 * spine.length,
            1. + 0.16 * lean.abs() + 0.12 * h - 0.15 * fold + 0.018 * breath
                - 0.27 * stand
                - 0.045 * m.run * w
                - 0.07 * m.heading.low
                + 0.035 * spine.arch,
        );
    };
    torso_frame();
    // Turn the seated silhouette itself. Both the coat and its stripes
    // expand with the near haunch, without a second outline at the hip.
    let haunch = |s: f64| 14. * (s * lean).max(0.) * smooth(pose.lift / 0.72);
    let (left, right) = (haunch(-1.), haunch(1.));
    let torso = || {
        c.path(-38., -39.);
        let belly = 25. + 7. * clock;
        let base = 43. - 2. * clock;
        c.curve(
            -52. - left,
            -33.,
            -65. - left * 1.35,
            4.,
            -49. - left,
            belly,
        );
        c.curve(-36. - left, base, 36. + right, base, 49. + right, belly);
        c.curve(65. + right * 1.35, 4., 52. + right, -33., 38., -39.);
        c.curve(
            23.,
            -53. - 12. * spine.arch,
            -23.,
            -53. - 12. * spine.arch,
            -38.,
            -39.,
        );
        c.close()
    };
    torso();
    let fur = m.look.fur();
    let (light, shade) = m.look.body();
    c.grad(-39., 72., light, shade);
    c.fill();
    c.save();
    torso();
    c.clip();
    if m.look.tabby() {
        if clock > 0.01 {
            for (x, angle, h) in [(-8., -0.24, 14.), (6., -0.07, 18.), (19., 0.13, 13.)] {
                c.start(x, -50., clock);
                c.rotate(angle);
                c.ellipse(0., 0., 3., h, fur.mark);
                c.restore();
            }
        }
        for side in [-1., 1.] {
            c.save();
            c.scale(side, 1.);
            for j in 0..3 {
                c.start(
                    59. + haunch(side) - j as f64 * 2.,
                    -16. + 12. * j as f64,
                    1.,
                );
                c.rotate(0.18);
                c.ellipse(0., 0., 17. - j as f64 * 2., 4.3, fur.mark);
                c.restore()
            }
            c.restore()
        }
    }
    c.oval(
        18. * shoulders - 14. * fold - 20. * lean,
        10.,
        37. - 5. * pose.lift,
        36.,
    );
    c.grad(-24., 65., tint(light, CREAM, 0.60), CREAM);
    c.fill();
    c.restore();
    if let Some(limb) = &lifted_hind {
        // Keep the leg markings inside the same contour as the back.
        // Cairo retains the path when returning to foot coordinates.
        torso();
        c.restore();
        c.save();
        c.clip();
        limb.haunch(c, m.look);
        c.restore();
        torso_frame();
    }
    torso();
    c.stroke(LINE, 3.);
    c.restore();
    if clock > 0.01 {
        c.layer(smooth((clock - 0.22) / 0.48), || {
            c.start(47., -8., 0.8 + 0.2 * clock);
            // Tuck the toes under an open haunch contour. The upper thigh
            // blends into the flank, leaving just the knee and hock outlined.
            c.start(-6., 1., 0.89);
            resting_foot(c, 0.84);
            c.restore();
            let curve = || {
                c.path(31., -8.);
                c.curve(27., 3., 17., 9., 3., 8.);
                c.curve(-13., 7., -17., -13., -5., -24.);
                c.curve(0., -29., 8., -30., 14., -28.);
            };
            curve();
            c.curve(25., -25., 33., -20., 31., -8.);
            c.grad(-28., 36., tint(light, shade, 0.40), shade);
            c.fill();
            curve();
            c.stroke(tint(fur.point, LINE, 0.62), 2.3);
            if m.look.tabby() {
                for (x, y) in [(21., -8.), (16., -1.)] {
                    c.path(x + 4., y - 4.);
                    c.curve(x + 4., y - 2., x - 2., y + 1., x - 7., y + 1.);
                    c.curve(x - 5., y - 2., x - 1., y - 4., x + 4., y - 4.);
                    c.paint(fur.mark);
                }
            }
            c.restore();
        });
    }
    if stepping {
        // Finish one limb at a time. The forepaw must retain its own
        // contour even in the tightly gathered phase of a gallop.
        // As the shoulder turns, the far foreleg slips behind the rib
        // cage and the nearer thigh gradually comes into view.
        c.layer(1. - smooth((w - 0.20) / 0.46), || {
            legs[1].draw(c, m, true);
            legs[1].draw(c, m, false);
        });
        for limb in &legs[2..] {
            let alpha = if limb.front {
                1.
            } else {
                smooth((w - 0.17) / 0.46)
            };
            c.layer(alpha, || {
                limb.draw(c, m, true);
                let (x, y) = limb.root;
                c.ellipse(
                    x,
                    y,
                    if limb.front { 12.5 } else { 16.6 },
                    if limb.front { 13. } else { 16.6 },
                    m.look.leg(),
                );
                limb.draw(c, m, false);
            });
        }
    }
    // Upper arms stay attached to the chest, behind the chin. Only the
    // forearm and wrist may pass in front of the muzzle during grooming.
    let front = |s: f64, overlay: bool| {
        let raise = if s > 0. { paw } else { 0. };
        let wash = if s > 0. { body.wash.max(clean) } else { 0. };
        let ready = (s * body.ready).max(0.);
        let reach = (s * body.reach).max(0.);
        let up = wash.max(raise).max(ready);
        let spread = 18. + fold * 4. - 10. * loaf + 5. * knead;
        let root = (chest + s * (spread + 4.), (hy + 44.).min(-24.));
        let weight = (knead + press * s) * 0.5;
        let (step_x, step_y) = pose.forepaw(s);
        let pad_x = chest - pose.chest_shift() + step_x + s * (spread + h * 11. + tuck_front * 7.)
            - stretch * 22.
            + h * 5. * (t * 6. + s).sin()
            - swaying * 10.
            + 4. * s * knead;
        let pad_y = -10. - 30. * h - 19. * tuck_front + h * s * 4. * (t * 6.).cos() + 1.3 * weight
            - 13. * (knead - weight)
            - 29. * loaf
            + step_y;
        // A curious raised paw hooks inward and flexes at the wrist.
        // The tap uncoils from that position, extends low, then folds back.
        let hook = beat(wave, 0.23, 0.34, 0.37, 0.55) + 0.62 * beat(wave, 0.56, 0.65, 0.67, 0.79);
        let flick = beat(wave, 0.27, 0.38, 0.42, 0.59) + 0.62 * beat(wave, 0.60, 0.69, 0.72, 0.83);
        let wipe = body
            .wipe
            .max(clean * beat((groom * 3.).fract(), 0.26, 0.62, 0.73, 0.97));
        let x = mix(pad_x, chest + s * (32. + 15. * hook), raise);
        let y = mix(pad_y, -56. + 8. * hook, raise);
        let x = mix(x, hx + 13. + 26. * wipe, wash);
        let y = mix(y, hy + 32. - 40. * wipe, wash);
        let x = mix(x, chest + 34. * s, ready) + s * 46. * reach;
        let y = mix(y, -41., ready) + 21. * reach;
        let elbow = (
            mix(
                mix(root.0, x, 0.37) + 4. * lean,
                chest + s * (30. + 10. * reach + 13. * wash + 6. * wipe + 4. * hook),
                up,
            ),
            mix(
                mix(root.1, y, 0.49),
                -30. - 9. * wash - 18. * wipe - 6. * reach,
                up,
            ),
        );
        let wrist = (
            mix(elbow.0, x, 0.66) + s * (6. * wash - 4. * raise),
            mix(elbow.1, y, 0.67) - 9. * reach + 4. * ready,
        );
        let draw = || {
            for edge in [true, false] {
                let paint = |k| if edge { LINE } else { k };
                let extra = if edge { 5. } else { 0. };
                if !overlay {
                    c.path(root.0, root.1);
                    c.curve(
                        root.0,
                        root.1 + 7.,
                        elbow.0 - s * 3. * up,
                        elbow.1,
                        elbow.0,
                        elbow.1,
                    );
                    c.stroke(paint(CREAM), 22. + extra);
                }
                // Let the upper and lower outlines meet at a single elbow.
                c.path(elbow.0, elbow.1);
                c.curve(
                    elbow.0 + s * 7. * up,
                    elbow.1 + 4. * wash,
                    wrist.0,
                    wrist.1,
                    wrist.0,
                    wrist.1,
                );
                c.stroke(paint(CREAM), 22. - 3. * up + extra);
                c.line(wrist.0, wrist.1, x, y, paint(CREAM), 21. - 3. * up + extra);
            }
            if overlay {
                c.dot(elbow.0, elbow.1, 9.5, CREAM);
            } else {
                c.layer(smooth(lean.abs()) * (1. - up), || {
                    foreleg_coat(c, m.look, root, elbow, wrist, lean.signum())
                });
            }
            c.start(x, y, 1.);
            c.scale(1. + 0.16 * weight, 1. - 0.17 * weight);
            mitten(
                c,
                0.,
                0.,
                1. + 0.045 * up - 0.26 * loaf,
                s * (0.16 * h + 0.28 * tuck_front - 0.48 * ready + 0.86 * reach - 0.3 * wash
                    + 0.33 * wipe
                    + raise * (0.2 + 0.39 * flick))
                    + 0.16 * press,
                smooth(raise * 1.42)
                    .max(0.87 * h)
                    .max(0.78 * ready * smooth(1. - reach * 1.8)),
            );
            c.restore();
        };
        if overlay {
            c.layer(smooth((wash.max(raise) - 0.43) / 0.37), draw);
        } else {
            draw();
        }
    };
    let on_clock = clock > 0. && clock >= m.perch;
    if !stepping && ledge < 0.72 && !on_clock {
        c.layer(1. - smooth((ledge - 0.36) / 0.36), || {
            front(-1., false);
            front(1., false);
        });
    }
    if fold < 0.65 {
        c.save();
        c.at(
            hx - 14. * m.heading.head + 7. * lean,
            hy + 35. - 7. * stand + 7. * pose.lift,
        );
        c.rotate(0.18 * lean);
        c.scale(1. - 0.31 * stand - 0.15 * lean.abs(), 1. - 0.18 * stand);
        c.path(-42., -4.);
        c.curve(-50., 28., 49., 28., 42., -4.);
        c.close();
        c.grad(-2., 23., 0x147567, 0x6fdcca);
        c.border(LINE, 2.6);
        c.path(-26., 15.);
        c.curve(-14., 20., 14., 20., 25., 15.);
        c.stroke(0x99f2c9, 1.6);
        bell(
            c,
            shoulders * 10. - 3. * lean,
            16.,
            0.09 * (t * 3.).sin()
                + 0.22 * w * m.travel * (m.stride - 0.63).sin()
                + m.pitch * 0.4
                + swaying * 0.36
                - 0.24 * m.load * shoulders,
        );
        c.restore();
    }
    let sill = |toes: bool| {
        if (!on_clock && ledge <= 0.36) || stepping {
            return;
        }
        let opacity = if on_clock {
            1.
        } else {
            smooth((ledge - 0.36) / 0.36)
        };
        c.layer(opacity, || {
            for s in [-1., 1.] {
                let peek = (s * body.peek).max(0.);
                let (x, y) = if on_clock {
                    // Track one pair of paws for the whole rise. The near
                    // foreleg reaches the rim a little before the other one.
                    let q = smooth((clock - 0.06 * (s + 1.)) / 0.88);
                    let x = mix(chest + s * (18. + 4. * fold) + 3., -28. + 27. * s, q);
                    let y = mix(-10., 3. + 1.6 * s + (t * 1.8).sin(), q);
                    (x, y)
                } else {
                    (
                        -16. + s * 23. + 5. * body.peek,
                        -11. + smooth((ledge - 0.36) / 0.64)
                            * (10. + s * 1.6 + (t * 1.8).sin() + 2. * peek),
                    )
                };
                if !toes {
                    leg(
                        c,
                        m.look,
                        (x, if on_clock { (hy + 44.).min(-32.) } else { -32. }),
                        (x - 3. + s * 7. * peek, y),
                        20.,
                        false,
                        true,
                    );
                    continue;
                }
                mitten(
                    c,
                    x - 3. + s * 7. * peek,
                    y,
                    1.,
                    s * (0.06 + 0.29 * peek),
                    0.,
                );
            }
        });
    };
    sill(false);
    c.start(hx, hy, 1.);
    let (sx, sy) = pose.head_scale();
    c.scale(sx - 0.22 * stand, sy - 0.23 * stand);
    c.rotate(tilt);
    let joy = pet
        .max(clean)
        .max(body.wash)
        .max(bath_time)
        .max(cheer)
        .max(stretch);
    head(
        c,
        m,
        hat,
        Expression {
            yaw: (0.28 - 0.18 * stand) * m.gaze.0 - 0.3 * fold + body.look * 0.57 + 0.27 * nuzzle,
            joy,
            yawn,
            nuzzle: pet * 3. + body.sniff * 4.,
            open: body.mouth + 0.3 * body.lick + 0.57 * pet + 0.72 * cheer + 0.58 * leap + 0.27 * h,
            chew: bite * 0.35,
            slow_blink: clock > 0.5,
            wow: body
                .listen
                .max(body.ask)
                .max(h)
                .max(leap)
                .max(m.run * w * 0.8)
                .max(m.heading.low)
                .max(m.pounce),
        },
    );
    c.restore();
    if !stepping && ledge < 0.36 {
        front(1., true);
    }
    if let Some(limb) = &lifted_hind {
        limb.raised_foot(c, m.look);
    }
    sill(true);
    if wrap > 0.08 {
        c.start(78., -22., smooth((wrap - 0.08) / 0.92));
        let tip = 1.8 * breath;
        let curled = |color, width| {
            c.path(2., -23.);
            c.curve(24., -2., -9., 23., -49., 7. + tip);
            c.stroke(color, width)
        };
        curled(LINE, 30.);
        curled(m.look.leg(), 24.);
        if m.look.tabby() {
            c.line(4., -12., 16., -16., fur.mark, 5.);
            c.line(-6., -6., 1., 6., fur.mark, 6.);
            c.line(-24., 0., -23., 12., fur.mark, 6.);
        }
        c.path(-40., 10. + tip);
        c.to(-49., 7. + tip);
        c.stroke(CREAM, 23.);
        c.restore()
    }
    c.restore();
    c.start(x, y, z);
    if snack > 0. {
        art::icon(
            c,
            Icon::Bowl,
            -35.,
            -15.,
            26. * beat(snack, 0., 0.13, 0.9, 1.),
        )
    }
    if toy > 0. {
        let scale = beat(toy, 0., 0.1, 0.9, 1.);
        art::icon(
            c,
            Icon::Yarn,
            81. * (toy * PI * 2.65).cos(),
            -15. - 26. * (toy * PI * 4.).sin().abs(),
            21. * scale,
        )
    }
    if bath > 0. {
        for i in 0..10 {
            let n = i as f64;
            art::bubble(
                c,
                (n * 5.3 + bath).sin() * 72.,
                -21. - (n * 41. + bath * 128.) % 152.,
                (6. + n * 0.85) * bath_time,
            )
        }
    }
    if cheer > 0. {
        for i in 0..5 {
            let a = i as f64 * 0.72 - 1.44;
            art::star(
                c,
                a.sin() * 99.,
                -112. - a.cos() * 92.,
                8. * cheer,
                0xffe783,
                0xf49b38,
            )
        }
    }
    c.restore()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neck_absorbs_the_stride_and_stays_low_on_the_hunt() {
        let sample = |speed: f64, stalk: f64| {
            let mut m = Motion::default();
            m.stalk = stalk;
            let mut height = (f64::INFINITY, f64::NEG_INFINITY);
            let mut reach = 0.;
            for i in 0..240 {
                m.step(1. / 120., false, false, Some((1., 0.)));
                m.drive(1. / 120., speed, 0., speed / 120.);
                if i >= 120 {
                    let (x, y, tilt) = neck(&m, &crate::stride::spine(&m));
                    height = (height.0.min(y), height.1.max(y));
                    reach += x / 120.;
                    assert!(tilt.abs() < 0.09);
                }
            }
            (height.0, height.1, reach)
        };
        let walk = sample(103., 0.);
        let run = sample(365., 0.);
        let stalk = sample(51., 1.);
        assert!(walk.1 - walk.0 > 1. && walk.1 - walk.0 < 4.);
        assert!(run.2 > walk.2 + 2. && run.1 - run.0 < 6.);
        assert!(stalk.0 > run.1 + 8. && stalk.1 - stalk.0 < 0.5);
    }

    #[test]
    fn rendered_contacts_are_stationary_in_both_axes() {
        // Check final pad centres, including integer GTK window placement,
        // body translation/scale, gait changes and diagonal pursuit.
        for (hz, z, d) in [(30., 198. / 248., -1.), (60., 1., 1.), (90., 1.25, -1.)] {
            let mut m = Motion::default();
            let mut world = (740.3, 390.8);
            let mut old = [None; 4];
            let mut contacts = [0; 4];
            let mut suspended = 0;
            for i in 0..(hz * 8.) as usize {
                let t = i as f64 / hz;
                let speed = 97. * beat(t, 0., 0.47, 6.9, 7.5) + 268. * beat(t, 1.2, 2.25, 4.5, 6.);
                let angle = 1.17 * (t * 2.05).sin();
                let vx = speed * d * angle.cos();
                let vy = speed * angle.sin();
                m.step(1. / hz, false, false, None);
                m.drive(1. / hz, vx, vy, speed / hz);
                world.0 += vx * z / hz;
                world.1 += vy * z / hz;
                let Some(pads) = m.pads else {
                    old = [None; 4];
                    continue;
                };
                let legs = moving_legs(&m, -61., -56., crate::stride::spine(&m).length);
                let ox = (world.0 - 124. * z).round();
                let oy = (world.1 - 230. * z).round();
                let sub = ((world.0 - ox) / z - 124., (world.1 - oy) / z - 230.);
                for (k, leg) in legs.into_iter().enumerate() {
                    let x = ox
                        + z * (124.
                            + sub.0
                            + crate::stride::shift(&m)
                            + crate::stride::width(m.walk) * leg.toe.0);
                    let y = oy + z * (230. + sub.1 + leg.toe.1);
                    assert!(
                        leg.toe.1 <= 6. && leg.toe.0.abs() < 112.,
                        "{hz}Hz t={t}, toe {:?}",
                        leg.toe
                    );
                    if pads[k].free == 0. {
                        if !leg.front {
                            assert_eq!(leg.curl, 0., "rear pad tilted on contact at {t}");
                        }
                        if let Some((px, py)) = old[k] {
                            let dx: f64 = x - px;
                            let dy: f64 = y - py;
                            assert!(dx.hypot(dy) < 1e-6, "paw {k} at {t}, error {dx},{dy}");
                            contacts[k] += 1;
                        }
                        old[k] = Some((x, y));
                    } else {
                        old[k] = None;
                    }
                }
                if speed > 350. && pads.iter().all(|p| p.free > 0.) {
                    suspended += 1;
                }
            }
            assert!(contacts.iter().all(|n| *n > hz as u32), "{contacts:?}");
            assert!(suspended > 0);
        }
    }
    #[test]
    fn reversing_with_a_low_tail_stays_inside_canvas() {
        use crate::behavior::{Brain, Field, Point};
        let f = Field {
            left: 124.,
            right: 1156.,
            top: 230.,
            bottom: 882.,
            scale: 1.,
        };
        let c = Canvas::new(248, 248);
        let dt = 1. / 60.;
        let mut b = Brain::new(Point::new(640., 600.), 27);
        let mut m = Motion::default();
        for i in 0..240 {
            m.look = Appearance::new(i % 4, 1);
            let dir = if (60..130).contains(&i) || i >= 180 {
                -1.
            } else {
                1.
            };
            let goal = Point::new(640. + 510. * dir, 600.);
            m.step(dt, false, false, Some((dir, 1.)));
            m.stalk = beat(i as f64, 89., 110., 160., 175.);
            b.approach(goal, mix(365., 51., m.stalk), dt, f, &mut m);
            c.clear();
            cat(&c, 124., 230., 1., &m, 6);
            assert!(c.edge_is_clear(), "clipped on frame {i}");
        }
    }
    #[test]
    fn sprint_and_pounce_stay_inside_canvas() {
        let c = Canvas::new(248, 248);
        let mut m = Motion::default();
        for j in 0..240 {
            let dir = if j < 120 { -1. } else { 1. };
            let q = (j % 120) as f64 / 120.;
            m.step(1. / 60., false, false, None);
            m.facing = dir;
            m.air = beat(q, 0.42, 0.55, 0.72, 0.82);
            m.pitch = m.air * (q - 0.6) * 5.;
            m.pounce = beat(q, 0.52, 0.6, 0.83, 0.92);
            m.stalk = beat(q, 0.28, 0.36, 0.42, 0.49);
            m.drive(1. / 60., dir * 365., 80. * (TAU * q).cos(), 365. / 60.);
            c.clear();
            cat(&c, 124., 230., 1., &m, 6);
            assert!(c.edge_is_clear(), "clipped at {j}");
        }
    }
    #[test]
    fn silhouette_inside_canvas() {
        let c = Canvas::new(248, 248);
        for (i, gesture) in [
            G::Rub,
            G::Wave,
            G::Leap,
            G::Stretch,
            G::Yawn,
            G::Groom,
            G::Yarn,
            G::Snack,
            G::Bath,
            G::Celebrate,
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..30 {
                let mut m = Motion::default();
                m.t = j as f64 * 0.28;
                let q = j as f64 / 30.;
                m.gaze = if j % 2 == 0 { (1., 1.) } else { (-1., -1.) };
                m.gesture = Some((gesture, q));
                c.clear();
                cat(&c, 124., 230., 1., &m, 6);
                assert!(c.edge_is_clear(), "gesture {i}, step {j}");
                m.gesture = None;
                match i % 4 {
                    0 => m.rest = q,
                    1 => {
                        m.swing = q * 2. - 1.;
                        m.held = 1.
                    }
                    _ => {
                        let dir = if i % 4 == 2 { -1. } else { 1. };
                        for _ in 0..(60 + 2 * j) {
                            m.drive(1. / 60., 84. * dir, 0., 84. / 60.);
                        }
                    }
                }
                c.clear();
                cat(&c, 124., 230., 1., &m, 6);
                assert!(c.edge_is_clear(), "transition {i}, step {j}");
            }
        }
    }
}
