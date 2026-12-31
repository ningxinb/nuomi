//! The display is animated in frame time. Only the persisted Focus deadline
//! determines the remaining seconds, including after a suspend or a restart.
use crate::{
    app::App,
    appearance::tint,
    art,
    draw::*,
    kitten,
    motion::{beat, mix, smooth, Gesture},
    pet::Focus,
};
use std::f64::consts::{PI, TAU};

const TOP: f64 = 131.;
const BUTTON: (f64, f64) = (60., 177.);
const INK: Color = 0x194842;

pub struct Clock {
    display: Option<Focus>,
    rise: f64,
    lift: f64,
    success: f64,
}
impl Clock {
    pub fn new(timer: Option<Focus>) -> Self {
        Self {
            display: timer,
            rise: if timer.is_some() { 1. } else { 0. },
            lift: if timer.is_some_and(|v| v.paused > 0) {
                1.
            } else {
                0.
            },
            success: 0.,
        }
    }
    pub fn complete(&mut self) {
        self.success = 1.45;
    }
    pub fn visible(&self) -> bool {
        self.display.is_some() && self.rise > 0.
    }
    pub fn step(&mut self, dt: f64, timer: Option<Focus>) -> bool {
        if let Some(f) = timer {
            self.display = Some(f);
            self.success = 0.;
        }
        let finished = self.success > 0.;
        self.success = (self.success - dt).max(0.);
        let paused = timer.is_some_and(|v| v.paused > 0);
        self.lift = (self.lift + dt * if paused || finished { 3.2 } else { -2.1 }).clamp(0., 1.);
        self.rise = if timer.is_some() || self.success > 0. {
            (self.rise + dt / 0.58).min(1.)
        } else {
            (self.rise - dt / 0.48).max(0.)
        };
        if self.rise == 0. && timer.is_none() {
            self.display = None;
        }
        finished && self.success == 0.
    }
    fn top(&self) -> f64 {
        mix(230., TOP, smooth(self.rise))
    }
    pub fn on_case(&self, (_, y): (f64, f64)) -> bool {
        self.visible() && y >= self.top() + 10.
    }
    pub fn on_button(&self, (x, y): (f64, f64)) -> bool {
        self.rise >= 0.8 && (x - BUTTON.0).hypot(y - self.top() - (BUTTON.1 - TOP)) <= 22.
    }
    pub fn draw(&self, c: &Canvas, a: &App) {
        let Some(timer) = a.pet.focus.or(self.display) else {
            return;
        };
        let t = a.motion.t;
        let fold = smooth(self.rise);
        let alert = smooth(self.lift);
        let left = timer.left(a.now);
        let paused = timer.paused > 0;
        let done = left == 0;
        let top = self.top();
        let hover = a.hovered && self.on_button(a.mouse) && !a.drag;
        // Reveal the bezel from under the paws while the kitten settles.
        // Keep the digits rigid and the contact shadow on the desktop.
        for i in 0..3 {
            c.oval(122., 228., 98. - i as f64 * 10., 8. - i as f64 * 1.2);
            c.rgba(0x392133, 0.07 * fold);
            c.fill();
        }
        c.save();
        if self.rise < 1. {
            c.round(0., 0., 248., 232., 0.);
            c.clip();
        }
        c.at(0., top - TOP);
        casing(c, alert, done);
        dial(c, timer.remaining(a.now), paused, done, hover);
        digits(c, left, if paused { 0x804921 } else { INK });
        c.restore();

        let mut m = a.motion.clone();
        // A pat still elicits a nuzzle. Keep large jumps and props off the dial.
        if !matches!(m.gesture, Some((Gesture::Rub | Gesture::Yawn, _))) {
            m.gesture = None;
        }
        let sleepy = beat(t % 15., 1.7, 2.8, 9.8, 10.8).max(beat(t % 15., 11., 11.35, 11.7, 12.2));
        m.cat.blink = m.cat.blink.max(sleepy * fold * (1. - alert));
        m.gaze.1 = mix(m.gaze.1, 0.5, fold * 0.5 * (1. - alert));
        m.held *= 1. - fold;
        m.landing *= 1. - fold;
        let z = mix(1., 0.834, fold);
        kitten::posed_cat(c, 124., top, z, &m, a.pet.hat, (fold, alert));
        if done && self.success > 0. {
            let q = 1. - self.success / 1.45;
            for (x, y, delay) in [(32., 64., 0.0), (181., 42., 0.11), (213., 74., 0.21)] {
                let k = beat(q, delay, delay + 0.18, 0.60 + delay, 0.96);
                if k > 0.01 {
                    art::star(c, x, y - 10. * q, 7. * k, 0xffe477, 0xc87d36);
                }
            }
        }
    }
}

fn casing(c: &Canvas, alert: f64, done: bool) {
    let tone = |a, b| tint(a, b, if done { 0. } else { alert });
    for x in [42., 176.] {
        c.round(x, 214., 25., 15., 5.);
        c.outlined(0x95583e, LINE, 2.8);
        c.line(x + 4., 224., x + 19., 224., 0xd39061, 2.);
    }
    c.round(19., TOP, 206., 90., 23.);
    c.grad(TOP, 83., tone(0x91e5d4, 0xffde90), tone(0x329883, 0xe78747));
    c.border(LINE, 3.3);
    c.round(21., TOP + 1., 202., 82., 21.);
    c.grad(TOP, 77., tone(0xb9f4e1, 0xffedaf), tone(0x65cbb1, 0xffb25d));
    c.fill();
    c.path(24., 159.);
    c.curve(24., 144., 29., 136., 45., 136.);
    c.to(188., 136.);
    c.stroke(tone(0xe5fff3, 0xfff7d7), 2.6);
    c.oval(126., 134., 80., 4.);
    c.rgba(0x613429, 0.17);
    c.fill();
    c.round(30., 144., 181., 65., 16.);
    c.outlined(tone(0x358578, 0xb06d3d), tone(0x28665c, 0x854c31), 1.8);
    c.round(32., 148., 177., 59., 14.);
    c.grad(148., 50., tone(0xfff9df, 0xfff3da), 0xfffdf2);
    c.fill();
    c.path(42., 151.);
    c.curve(49., 148., 87., 150., 100., 150.);
    c.stroke(WHITE, 1.6);
}
fn dial(c: &Canvas, fraction: f64, paused: bool, done: bool, hover: bool) {
    let (x, y) = BUTTON;
    let ink = if paused { 0xb5602d } else { 0x227967 };
    c.dot(x, y, 19., if paused { 0xffdeb0 } else { 0xddece0 });
    if fraction > 0. {
        c.arc(x, y, 17., -PI / 2., -PI / 2. + TAU * fraction);
        c.stroke(ink, 3.8);
    }
    c.dot(x, y, 13., if hover { ink } else { 0xfffdf5 });
    let fg = if hover { WHITE } else { ink };
    if done {
        c.path(x - 7., y);
        c.to(x - 2., y + 5.);
        c.to(x + 7., y - 5.);
        c.stroke(fg, 3.6);
    } else if paused {
        c.poly(&[(x - 4., y - 7.), (x + 7., y), (x - 4., y + 7.)]);
        c.paint(fg);
    } else {
        for dx in [-4., 4.] {
            c.line(x + dx, y - 5.5, x + dx, y + 5.5, fg, 3.8);
        }
    }
}

// Fixed-width, round-ended numerals, independent of the system font and DPI.
fn digits(c: &Canvas, seconds: u64, ink: Color) {
    let minutes = seconds / 60;
    let hundred = minutes >= 100;
    c.save();
    c.at(90., 162.);
    if hundred {
        c.scale(0.818, 1.);
    }
    let mut x = 0.;
    let mut number = |n: u64, colon: bool| {
        if colon {
            for y in [9., 22.] {
                c.dot(x + 0.5, y, 2.85, ink);
            }
            x += 10.;
        }
        c.save();
        c.at(x, 0.);
        numeral(c, n, ink);
        c.restore();
        x += 26.;
    };
    if hundred {
        number(minutes / 100, false);
    }
    number(minutes / 10 % 10, false);
    number(minutes % 10, false);
    number(seconds / 10 % 6, true);
    number(seconds % 10, false);
    c.restore();
}
fn numeral(c: &Canvas, d: u64, ink: Color) {
    match d {
        0 => c.round(0., 0., 16., 30., 8.),
        1 => {
            c.path(2., 6.);
            c.to(10., 0.);
            c.to(10., 30.);
            c.stroke(ink, 4.7);
            c.path(3., 30.);
            c.to(16., 30.);
        }
        2 => {
            c.path(0., 6.);
            c.curve(2., -3., 16., -2., 16., 7.);
            c.curve(16., 14., 5., 20., 0., 30.);
            c.to(16., 30.);
        }
        3 => {
            c.path(1., 3.);
            c.curve(5., -2., 15., -1., 15., 6.5);
            c.curve(15., 12., 11., 14., 6., 14.);
            c.curve(22., 13., 17., 37., 0., 28.);
        }
        4 => {
            c.path(13., 30.);
            c.to(13., 0.);
            c.to(-1., 20.);
            c.to(17., 20.);
        }
        5 => {
            c.path(15., 0.);
            c.to(2., 0.);
            c.to(1., 13.);
            c.curve(18., 6., 21., 27., 11., 29.5);
            c.curve(7., 31., 3., 30., 0., 28.);
        }
        6 | 9 => {
            if d == 9 {
                c.at(16., 30.);
                c.rotate(PI);
            }
            c.path(14., 0.);
            c.curve(6., 0., 0., 7., 0., 20.);
            c.curve(0., 34., 16., 33., 16., 22.);
            c.curve(16., 12., 5., 10., 0., 19.);
        }
        7 => {
            c.path(0., 0.);
            c.to(16., 0.);
            c.to(4., 30.);
        }
        _ => {
            c.oval(8., 7., 7.3, 7.1);
            c.stroke(ink, 4.7);
            c.oval(8., 22., 8.3, 8.1);
        }
    }
    c.stroke(ink, 4.7);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Action, appearance::Appearance, pet::Pet, ui};
    #[test]
    fn clock_button_and_keyboard_share_the_deadline() {
        let mut a = App::new(Pet::new(100, 1), 100);
        a.hit(a.key('6' as u32, false).unwrap());
        a.tick(0.7, 130, 1);
        assert_eq!(a.pet.focus_minutes, 15);
        assert_eq!(a.pet.focus.unwrap().left(a.now), 870);
        a.mouse = BUTTON;
        assert_eq!(a.button(1), Some(Action::ToggleFocus));
        a.hit(a.button(1).unwrap());
        a.tick(1., 910, 1);
        assert_eq!(a.pet.focus.unwrap().left(a.now), 870);
        a.mouse = (144., 177.);
        assert_eq!(a.button(1), None);
        assert_eq!(a.button(3), Some(Action::Tasks));
        a.hit(a.key(32, false).unwrap());
        a.tick(0.7, 1779, 1);
        assert_eq!(a.pet.focus.unwrap().left(a.now), 1);
        let coins = a.pet.coins;
        a.tick(0.02, 1780, 1);
        assert!(a.clock.visible() && a.pet.focus.is_none());
        assert_eq!(a.pet.focused, 15);
        a.tick(1.5, 1783, 1);
        a.tick(0.6, 1784, 1);
        assert!(!a.clock.visible());
        assert_eq!(a.pet.coins, coins + 30);
        assert_eq!(a.key(32, false), None);
    }
    #[test]
    fn preset_restarts_a_running_or_paused_clock_without_credit() {
        let mut a = App::new(Pet::new(100, 1), 100);
        let coins = a.pet.coins;
        a.hit(a.key('5' as u32, false).unwrap());
        a.tick(1., 131, 1);
        assert_eq!(a.pet.focus.unwrap().left(a.now), 269);
        a.hit(a.key('5' as u32, false).unwrap());
        assert_eq!(a.pet.focus.unwrap().until, 431);
        assert_eq!(a.pet.focus.unwrap().paused, 0);
        for (key, minutes) in [('5', 5), ('6', 15), ('7', 25), ('8', 45)] {
            a.tick(1., a.now + 30, 1);
            a.hit(a.key(' ' as u32, false).unwrap());
            assert!(a.pet.focus.unwrap().paused > 0);
            a.hit(a.key(key as u32, false).unwrap());
            let f = a.pet.focus.unwrap();
            assert_eq!(f.minutes, minutes);
            assert_eq!(f.paused, 0);
            assert_eq!(f.left(a.now), minutes as u64 * 60);
        }
        assert_eq!(a.pet.focused, 0);
        assert_eq!(a.pet.coins, coins);
    }
    #[test]
    fn focus_blocks_games_until_escape_and_respects_open_panels() {
        let mut a = App::new(Pet::new(100, 1), 100);
        for paused in [false, true] {
            a.hit(a.key('5' as u32, false).unwrap());
            if paused {
                a.hit(a.key(' ' as u32, false).unwrap());
            }
            for key in '1'..='4' {
                assert_eq!(a.key(key as u32, false), None);
            }
            a.hit(Action::Tasks);
            a.hit(a.key(0xff1b, false).unwrap());
            assert!(!a.panel_open && a.pet.focus.is_some());
            a.hit(a.key(0xff1b, false).unwrap());
            assert!(a.pet.focus.is_none());
            assert_eq!(a.pet.focused, 0);
            a.hit(a.key('4' as u32, false).unwrap());
            assert!(a.hunt.is_some());
            a.hit(a.key(0xff1b, false).unwrap());
            assert!(a.hunt.is_none());
        }
    }
    #[test]
    fn cancel_returns_to_the_same_size_without_credit() {
        let mut a = App::new(Pet::new(0, 1), 0);
        let before = a.dimensions();
        a.hit(Action::Focus(45));
        a.tick(1., 65, 1);
        a.hit(Action::Cancel);
        a.tick(1., 3000, 1);
        assert!(!a.clock.visible());
        assert_eq!(a.dimensions(), before);
        assert_eq!(a.pet.focused, 0);
    }
    #[test]
    fn all_sizes_and_costumes_fit_while_rising_and_resting() {
        for size in 0..3 {
            let mut p = Pet::new(0, 1);
            p.size = size;
            let mut a = App::new(p, 0);
            let (w, h) = a.dimensions();
            let c = Canvas::desktop(w, h);
            for i in 0..=32 {
                a.motion.look = Appearance::new(i % 4, i % 6);
                a.pet.hat = if i <= 16 { 6 } else { i % 7 };
                if i == 0 {
                    a.hit(Action::Focus(5));
                }
                if i == 13 {
                    a.hit(Action::ToggleFocus);
                }
                a.tick(0.05, i as u64, 1);
                a.motion.t = i as f64 * 0.43;
                ui::draw(&c, &a);
                assert!(c.edge_is_clear(), "size={size}, frame={i}");
            }
        }
    }
}
