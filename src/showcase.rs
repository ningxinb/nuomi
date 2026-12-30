//! A reproducible miniature desktop. The pointer and the window are scripted;
//! every movement of the cat comes from the production controller.
use crate::{
    behavior::*,
    draw::*,
    kitten,
    motion::{smooth, Motion},
};

/// One uninterrupted shot. Reverse at a walk, in a crouch and at a gallop
/// using the same braking and foot contacts as desktop exploration.
#[test]
#[ignore = "export the 60 Hz turning study to NUOMI_FRAMES"]
fn turns() {
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    let field = Field {
        left: 130.,
        right: 638.,
        top: 0.,
        bottom: 216.,
        scale: 1.,
    };
    let mut brain = Brain::new(Point::new(196., field.bottom), 27);
    let mut m = Motion::default();
    let c = Canvas::new(768, 248);
    let dt = 1. / 60.;
    for i in 0..600 {
        let t = i as f64 * dt;
        let right = t < 2.35 || (5.0..7.1).contains(&t);
        let goal = Point::new(if right { field.right } else { field.left }, field.bottom);
        let low = crate::motion::beat(t, 3.55, 4.02, 6.15, 6.56);
        let speed = if t < 6.15 { 103. - 52. * low } else { 365. };
        let look = ((goal.x - brain.pos.x) / 80.).clamp(-1., 1.);
        m.step(dt, false, false, Some((look, 0.18 + 0.26 * low)));
        m.stalk = low;
        brain.approach(goal, speed, dt, field, &mut m);
        c.round(0., 0., 768., 248., 0.);
        c.grad(0., 210., 0xc7e4e5, 0xffedcb);
        c.fill();
        c.dot(649., 64., 32., 0xfff5d6);
        for (y, rise, color) in [(154., -69., 0xb2d4c8), (156., 48., 0x8dbdb7)] {
            c.path(0., y);
            c.curve(275., y + rise, 472., y - rise * 1.7, 768., y - 9.);
            c.to(768., 190.);
            c.to(0., 190.);
            c.paint(color);
        }
        c.rect(0., 186., 768., 62., 0., 0xf7dfbe);
        c.line(0., 187., 768., 187., 0xfff1d7, 3.);
        kitten::cat(&c, brain.pos.x, brain.pos.y, 1., &m, 1);
        c.png(&format!("{dir}/turn{i:03}.png"));
    }
}
#[test]
#[ignore = "export the controller demonstration to NUOMI_FRAMES"]
fn choreography() {
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    let field = Field {
        left: 99.,
        right: 669.,
        top: 184.,
        bottom: 416.,
        scale: 0.8,
    };
    let mut brain = Brain::new(Point::new(604., 416.), 27);
    let mut m = Motion::default();
    let c = Canvas::new(768, 444);
    for i in 0..575 {
        let t = i as f64 / 30.;
        let glide = |a: f64, b: f64| smooth((t - a) / (b - a));
        let pointer = Point::new(
            451. - 45. * glide(0.90, 1.55) - 356. * glide(3.2, 4.35) + 635. * glide(4.94, 7.),
            367. - 46. * (t * 4.).sin() * glide(3.2, 3.65) * (1. - glide(6.5, 7.)),
        );
        let wx = 417. - 27. * glide(10., 11.5);
        let wy = 225. + 24. * glide(10., 11.5);
        let mut edges = Vec::new();
        if t >= 7.6 && t < 17.15 {
            edges.push(Ledge {
                window: 17,
                lo: wx + 89.,
                hi: wx + 223.,
                y: wy,
                lower: false,
            });
            edges.push(Ledge {
                window: 28,
                lo: 123.,
                hi: 257.,
                y: 296.,
                lower: false,
            });
        }
        let cursor = if t < 7.32 { Some(pointer) } else { None };
        for k in 0..2 {
            let look = brain.look().map(|p| {
                (
                    ((p.x - brain.pos.x) / 90.).clamp(-1., 1.),
                    ((p.y - brain.pos.y + 80.) / 85.).clamp(-1., 1.),
                )
            });
            m.step(1. / 60., false, false, look);
            brain.step(
                1. / 60.,
                field,
                cursor,
                &edges,
                &mut m,
                Input {
                    enabled: true,
                    follow: (3.22..7.3).contains(&t),
                    request: i == 235 && k == 0,
                    ..Default::default()
                },
            );
        }
        c.round(0., 0., 768., 444., 0.);
        c.grad(0., 444., 0xadc8dc, 0xffe0bd);
        c.fill();
        c.dot(122., 117., 44., 0xffebbc);
        for (y, b, k) in [
            (284., 62., 0xa2c5bf),
            (342., -52., 0x80acaa),
            (395., 48., 0x599396),
        ] {
            c.path(0., y);
            c.curve(209., y - b, 440., y + b, 768., y - b * 0.52);
            c.to(768., 444.);
            c.to(0., 444.);
            c.paint(k)
        }
        if !edges.is_empty() {
            for (wx, wy, green) in [(wx, wy, true), (34., 296., false)] {
                for n in 1..7 {
                    let n = n as f64;
                    c.round(wx - n, wy + 4. - n, 312. + n * 2., 165. + 2. * n, 16. + n);
                    c.rgba(0x304158, 0.035);
                    c.fill()
                }
                c.round(wx, wy, 312., 165., 16.);
                c.outlined(0xfffbf4, 0xe6e0db, 1.4);
                c.line(wx + 1., wy + 31., wx + 311., wy + 31., 0xeee6dc, 1.2);
                for j in 0..3 {
                    c.dot(
                        wx + 18. + 15. * j as f64,
                        wy + 16.,
                        4.5,
                        [0xf69280, 0xebc066, 0x6bb69c][j],
                    )
                }
                c.rect(
                    wx + 22.,
                    wy + 55.,
                    61.,
                    60.,
                    14.,
                    if green { 0xc4e5df } else { 0xfce0bf },
                );
                crate::art::paw(
                    &c,
                    wx + 52.,
                    wy + 85.,
                    16.,
                    if green { 0x538e8a } else { 0xd4995e },
                );
                for (j, w) in [172., 130., 148.].into_iter().enumerate() {
                    c.rect(wx + 105., wy + 60. + j as f64 * 20., w, 8., 4., 0xe5e0d8)
                }
            }
        }
        kitten::cat(&c, brain.pos.x, brain.pos.y, 0.8, &m, 1);
        if let Some(p) = cursor {
            c.start(p.x, p.y, 1.);
            c.poly(&[
                (0., 0.),
                (2., 23.),
                (7., 18.),
                (12., 27.),
                (16., 25.),
                (11., 16.),
                (19., 15.),
            ]);
            c.outlined(0x353039, WHITE, 1.7);
            c.restore()
        }
        c.png(&format!("{dir}/scene{i:03}.png"))
    }
}

#[test]
#[ignore = "export posture reference sheets to NUOMI_FRAMES"]
fn poses() {
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    for (speed, name) in [(102., "walk"), (365., "sprint"), (50., "stalk")] {
        let c = Canvas::new(248 * 4, 188 * 3);
        c.rect(0., 0., 992., 564., 0., 0xd3e3de);
        let mut m = Motion::default();
        if speed < 60. {
            m.stalk = 1.
        }
        for _ in 0..180 {
            m.step(1. / 60., false, false, None);
            m.drive(1. / 60., -speed, 0., speed / 60.);
        }
        for i in 0..12 {
            let dist = m.stride_length() / 12.;
            m.step(dist / speed, false, false, None);
            m.drive(dist / speed, -speed, 0., dist);
            kitten::cat(
                &c,
                124. + (i % 4) as f64 * 248.,
                168. + (i / 4) as f64 * 188.,
                1.,
                &m,
                1,
            );
        }
        c.png(&format!("{dir}/{name}.png"));
    }
}

/// Sweep the turn and crouch in both directions, at the actual desktop scale.
#[test]
#[ignore = "export head pose comparisons to NUOMI_FRAMES"]
fn profile_sheet() {
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    let c = Canvas::new(1000, 774);
    c.rect(0., 0., 1000., 774., 0., 0xdcefe9);
    for (row, (speed, low, sign)) in [
        (100., 0., -1.),
        (56., 1., -1.),
        (347., 0., -1.),
        (62., 1., 1.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut m = Motion::default();
        for i in 0..80 {
            let dt = 1. / 60.;
            m.step(dt, false, false, Some((sign * 0.78, 0.25)));
            m.stalk = low;
            m.crouch = low * 0.65;
            m.drive(dt, speed * sign, 0., speed * dt);
            if let Some(col) = [4, 10, 18, 65].iter().position(|n| *n == i) {
                kitten::cat(
                    &c,
                    125. + col as f64 * 250.,
                    181. + row as f64 * 193.,
                    1.,
                    &m,
                    1,
                );
            }
        }
    }
    c.png(&format!("{dir}/profile.png"));
}

#[test]
#[ignore = "export coat and breed samples to NUOMI_FRAMES"]
fn breeds() {
    use crate::appearance::{Appearance, BREEDS, COLORS};
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    let c = Canvas::new(1260, 800);
    c.rect(0., 0., 1260., 800., 0., 0xdfeee9);
    for breed in 0..BREEDS.len() {
        for color in 0..COLORS.len() {
            let mut m = Motion::default();
            m.look = Appearance::new(breed, color);
            kitten::cat(
                &c,
                95. + 210. * color as f64,
                180. + 200. * breed as f64,
                0.91,
                &m,
                1,
            );
        }
    }
    c.png(&format!("{dir}/breeds.png"));
}
