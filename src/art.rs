//! Original vector artwork. Pet local coordinates are anchored between the feet.
use crate::draw::*;
use std::f64::consts::{PI, TAU};
pub const HONEY: Color = 0xffb348;
const ROSE: Color = 0xf58180;

pub fn star(c: &Canvas, x: f64, y: f64, r: f64, k: Color, line: Color) {
    c.start(x, y, r / 10.);
    let mut pts = [(0., 0.); 10];
    for (i, p) in pts.iter_mut().enumerate() {
        let a = i as f64 * PI / 5. - PI / 2.;
        let z = if i % 2 == 0 { 9.5 } else { 5.5 };
        *p = (z * a.cos(), z * a.sin())
    }
    c.poly(&pts);
    c.outlined(k, line, 2.);
    c.restore()
}
pub fn twinkle(c: &Canvas, x: f64, y: f64, r: f64, k: Color) {
    c.start(x, y, r);
    c.path(0., -1.);
    c.curve(0.18, -0.22, 0.18, -0.22, 0.8, 0.);
    c.curve(0.18, 0.22, 0.18, 0.22, 0., 1.);
    c.curve(-0.18, 0.22, -0.18, 0.22, -0.8, 0.);
    c.curve(-0.18, -0.22, -0.18, -0.22, 0., -1.);
    c.paint(k);
    c.restore();
}
pub fn heart(c: &Canvas, x: f64, y: f64, r: f64, k: Color) {
    c.start(x, y, r / 10.);
    c.path(0., 9.);
    c.curve(-18., -2., -6., -14., 0., -6.);
    c.curve(6., -14., 18., -2., 0., 9.);
    c.paint(k);
    c.restore()
}
pub fn paw(c: &Canvas, x: f64, y: f64, r: f64, k: Color) {
    c.start(x, y, r / 10.);
    for (a, b, d) in [
        (-7.8, -1.8, -0.45),
        (-3., -6.5, -0.18),
        (3., -6.5, 0.18),
        (7.8, -1.8, 0.45),
    ] {
        c.start(a, b, 1.);
        c.rotate(d);
        c.ellipse(0., 0., 2.2, 3.25, k);
        c.restore()
    }
    c.path(0., -1.);
    c.curve(4., -1., 10., 7., 5., 9.);
    c.curve(3., 10., 1., 8., 0., 8.);
    c.curve(-1., 8., -3., 10., -5., 9.);
    c.curve(-10., 7., -4., -1., 0., -1.);
    c.paint(k);
    c.restore()
}

pub fn accessory(c: &Canvas, id: usize, x: f64, y: f64, z: f64, t: f64) {
    c.start(x, y, z);
    match id {
        1 => {
            c.rotate(t.sin() * 0.09);
            c.path(0., 5.);
            c.curve(-1., -4., -3., -11., -9., -13.);
            c.stroke(LINE, 4.);
            c.path(-2., -6.);
            c.curve(-16., -3., -22., -11., -22., -17.);
            c.curve(-12., -20., -2., -17., -2., -6.);
            c.outlined(0x85bf68, LINE, 2.7);
            c.path(0., -3.);
            c.curve(1., -17., 8., -23., 23., -22.);
            c.curve(24., -9., 15., -2., 0., -3.);
            c.outlined(0xb3dc73, LINE, 2.7);
            c.line(5., -7., 12., -13., 0x73ac54, 2.);
        }
        2 => {
            for side in [-1., 1.] {
                c.save();
                c.scale(side, 1.);
                c.path(2., -6.);
                c.curve(21., -22., 26., -13., 24., 3.);
                c.curve(23., 15., 15., 13., 2., 4.);
                c.close();
                c.outlined(0xf77175, LINE, 2.8);
                c.line(7., -1., 14., -3., 0xcd515e, 2.4);
                c.dot(18., -9., 2.3, 0xffc3bf);
                c.restore()
            }
            c.round(-6., -8., 12., 14., 5.);
            c.outlined(0xffaaa5, LINE, 2.5);
        }
        3 => {
            c.path(-25., 0.);
            c.curve(-28., -9., -15., -8., -12., -14.);
            c.curve(-8., -23., 9., -20., 14., -12.);
            c.curve(29., -10., 31., 4., 21., 6.);
            c.curve(6., 10., -23., 11., -25., 0.);
            c.outlined(WHITE, LINE, 2.8);
            c.oval(0., -6., 11., 9.);
            c.outlined(0xffbb27, 0xe39326, 1.8);
            c.dot(-4., -9., 2.5, 0xffef9a)
        }
        4 => {
            c.poly(&[
                (-21., 1.),
                (-26., -23.),
                (-12., -13.),
                (0., -30.),
                (12., -13.),
                (26., -23.),
                (21., 1.),
            ]);
            c.grad(-30., 30., 0xffea78, 0xfba52c);
            c.border(LINE, 2.8);
            for (x, y) in [(-26., -23.), (0., -30.), (26., -23.)] {
                c.oval(x, y, 3.4, 3.4);
                c.outlined(0xffdf58, LINE, 2.)
            }
            c.round(-22., -4., 44., 8., 4.);
            c.outlined(0xffdf58, LINE, 2.4);
            c.oval(0., -11., 4., 5.);
            c.outlined(ROSE, LINE, 1.8);
        }
        5 => {
            c.path(-26., 3.);
            c.curve(-30., -40., 30., -40., 26., 3.);
            c.close();
            c.outlined(0xfa606a, LINE, 2.9);
            for (x, y) in [(-16., -6.), (-9., -15.), (0., -7.), (9., -15.), (16., -6.)] {
                c.ellipse(x, y, 1.6, 2.6, 0xffebbd)
            }
            c.poly(&[
                (-17., -22.),
                (-4., -27.),
                (-2., -34.),
                (3., -34.),
                (4., -27.),
                (17., -22.),
                (7., -21.),
                (0., -16.),
                (-7., -21.),
            ]);
            c.outlined(0x8ed283, LINE, 2.3);
        }
        6 => {
            c.path(-25., -2.);
            c.to(-9., -37.);
            c.to(9., -42.);
            c.to(24., -32.);
            c.to(9., -32.);
            c.to(26., 0.);
            c.close();
            c.outlined(0x7867ad, LINE, 2.7);
            c.line(-19., -10., 18., -10., 0xffbc63, 6.);
            c.oval(0., 0., 36., 7.);
            c.outlined(0x9182ce, LINE, 2.8);
            star(c, 0., -14., 7., 0xffe982, 0x62464b);
            star(c, 24., -30., 5., 0xffe982, 0x62464b)
        }
        _ => (),
    }
    c.restore()
}

#[derive(Clone, Copy)]
pub enum Icon {
    Bowl,
    Yarn,
    Moon,
    Fish,
}
pub fn bubble(c: &Canvas, x: f64, y: f64, r: f64) {
    c.oval(x, y, r, r);
    c.rgba(0xd1f6ff, 0.85);
    c.border(0x62b5ce, r * 0.13);
    c.arc(x, y, r * 0.63, 3.65, 4.7);
    c.stroke(WHITE, r * 0.24);
}
pub fn icon(c: &Canvas, i: Icon, x: f64, y: f64, r: f64) {
    c.start(x, y, r / 12.);
    match i {
        Icon::Bowl => {
            for (x, y) in [(-6., -3.), (5., -5.), (-1., -6.), (1., -3.)] {
                c.oval(x, y, 3.5, 3.5);
                c.outlined(0xf9aa51, 0x794739, 1.25)
            }
            c.path(-9., -1.);
            c.to(-11., 7.);
            c.curve(-8., 10., 8., 10., 11., 7.);
            c.to(9., -1.);
            c.close();
            c.outlined(0xff8e78, LINE, 1.4);
            c.round(-10., -3., 20., 3.6, 1.8);
            c.outlined(0xffbd94, LINE, 1.2);
            paw(c, 0., 4.7, 3., 0xfff4db)
        }
        Icon::Yarn => {
            c.path(4., 6.);
            c.curve(8., 3., 9., 11., 13., 7.);
            c.stroke(0x974052, 1.6);
            c.oval(-1., 0., 9.8, 9.8);
            c.outlined(0xff8899, LINE, 1.4);
            for i in 0..3 {
                let n = i as f64 * 3.;
                c.path(-10. + n, -3. - n);
                c.curve(-5. + n, -1. - n, 1. + n, 5. - n, 2. + n, 9. - n);
                c.stroke(0xae4e66, 1.05)
            }
            c.line(-8., 6., -4., 1., 0xae4e66, 1.2);
            c.line(-5., 8., -1., 4., 0xae4e66, 1.2);
            c.line(3., -4., 6., -7., 0xae4e66, 1.2);
        }
        Icon::Moon => {
            c.path(-2., -10.);
            c.curve(-15., -6., -11., 11., 1., 10.);
            c.curve(6., 10., 10., 7., 10., 3.);
            c.curve(2., 6., -5., -2., -2., -10.);
            c.outlined(0xffce58, LINE, 1.35);
            star(c, 5., -6., 4.6, 0xffdf7d, 0xbd8439);
        }
        Icon::Fish => {
            c.oval(-2., 0., 8., 6.);
            c.outlined(0x6dc2d6, LINE, 1.4);
            c.poly(&[(5., 0.), (11., -6.), (11., 6.)]);
            c.outlined(0xffbd6d, LINE, 1.4);
            c.dot(-5., -1., 1.2, LINE);
            c.line(0., -3., 2., -1., 0xebfffb, 1.4);
            c.line(0., 1., 2., 3., 0xebfffb, 1.4)
        }
    }
    c.restore()
}

fn daisy(c: &Canvas, x: f64, y: f64, r: f64, k: Color) {
    c.start(x, y, r);
    for _ in 0..5 {
        c.rotate(TAU / 5.);
        c.ellipse(0., -0.57, 0.34, 0.52, k)
    }
    c.dot(0., 0., 0.38, 0xffb335);
    c.restore()
}
pub fn treasure(c: &Canvas, i: usize, x: f64, y: f64, r: f64) {
    c.start(x, y, r / 12.);
    match i {
        0 => daisy(c, 0., 0., 10., 0xfff9eb),
        1 => {
            for _ in 0..4 {
                c.rotate(PI / 2.);
                heart(c, 0., -5., 5.6, 0x45b07e)
            }
        }
        2 => {
            c.dot(-4., 2., 6., 0xf36d7e);
            c.dot(4., 4., 6., 0xdc526d);
            c.ellipse(1., -6., 6., 3., 0x619f61);
            c.dot(-6., 0., 1.6, WHITE)
        }
        3 => {
            c.oval(0., 0., 11., 9.);
            c.outlined(0xffc0a6, 0xd47872, 1.3);
            for n in -2..=2 {
                c.line(0., 8., n as f64 * 4., -5., 0xd47872, 1.)
            }
        }
        4 => star(c, 0., 0., 11., 0xff8f69, 0xe76c60),
        5 => bubble(c, 0., 0., 10.),
        6 => icon(c, Icon::Moon, 0., 0., 11.),
        7 => {
            c.poly(&[(0., -11.), (9., -2.), (0., 11.), (-9., -2.)]);
            c.outlined(0xae9be7, 0x7768a8, 1.4);
            twinkle(c, 2., -3., 5., WHITE)
        }
        _ => {
            c.line(0., 0., 11., -11., HONEY, 3.);
            star(c, -2., 2., 9., 0xffdc65, 0xfb9f23)
        }
    }
    c.restore()
}
