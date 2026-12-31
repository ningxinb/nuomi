//! There is a single desktop mode. Only explicit game shortcuts add objects
//! around the cat. No UI visibility is restored from old profiles.
use crate::{
    game::*,
    motion::{Gesture as G, Motion},
    pet::*,
};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Care(Care),
    Trick(G),
    Wear(usize),
    Trip(usize),
    Unpack,
    Claim,
    Start(usize),
    Stop,
    Pause,
    Board,
    Star,
    Focus(u32),
    ToggleFocus,
    Cancel,
    Top,
    Roam,
    Quiet,
    Hotkeys,
    Follow,
    Perch,
    Tasks,
    Resize(i32),
    Quit,
}
pub struct Hunt {
    pub star: usize,
    pub caught: u32,
    pub end: f64,
}
pub const SPOTS: [(f64, f64); 6] = [
    (29., 63.),
    (219., 120.),
    (29., 213.),
    (215., 68.),
    (23., 145.),
    (126., 27.),
];
pub struct App {
    pub pet: Pet,
    pub now: u64,
    pub clock: crate::focus::Clock,
    pub motion: Motion,
    pub mouse: (f64, f64),
    pub drag: bool,
    pub game: Option<Game>,
    pub paused: bool,
    pub left: bool,
    pub right: bool,
    pub quit: bool,
    pub dirty: bool,
    pub hovered: bool,
    pub hunt: Option<Hunt>,
    last_pet: Option<f64>,
    rng: Rng,
    pub panel_open: bool,
    pub follow: bool,
    pub perch_request: bool,
    pub attention: Option<(f64, f64)>,
}
impl App {
    pub fn new(mut pet: Pet, now: u64) -> Self {
        pet.folded = true;
        // Old releases persisted an easily mistyped single-key toggle.
        pet.top = true;
        let mut motion = Motion::default();
        motion.look = pet.look;
        if pet.sleeping {
            motion.rest = 1.
        }
        Self {
            clock: crate::focus::Clock::new(pet.focus),
            pet,
            now,
            motion,
            mouse: (-1., -1.),
            drag: false,
            game: None,
            paused: false,
            left: false,
            right: false,
            quit: false,
            dirty: false,
            hovered: false,
            hunt: None,
            last_pet: None,
            rng: Rng(now),
            panel_open: false,
            follow: false,
            perch_request: false,
            attention: None,
        }
    }
    pub fn dimensions(&self) -> (i32, i32) {
        if self.game.is_some() {
            (404, 510)
        } else {
            let n = [198, 248, 310][self.pet.size];
            (n, n)
        }
    }
    pub fn scale(&self) -> f64 {
        if self.game.is_some() {
            1.
        } else {
            self.dimensions().0 as f64 / 248.
        }
    }
    pub fn calendar(&mut self, now: u64, day: u64) {
        let before = self.pet.clone();
        self.pet.tick(now, day);
        if before.sleeping && !self.pet.sleeping {
            self.motion.play(G::Stretch)
        }
        if before.focus.is_some() && self.pet.focus.is_none() {
            self.clock.complete();
        } else if before.trip.is_some_and(|(_, t)| self.now < t && now >= t) {
            self.motion.play(G::Celebrate);
        }
        self.dirty |= before != self.pet;
        self.now = now;
    }
    pub fn tick(&mut self, dt: f64, now: u64, day: u64) {
        if self.now != now {
            self.calendar(now, day)
        }
        if self.clock.step(dt, self.pet.focus) {
            self.motion.play(G::Celebrate);
        }
        let gaze = if let Some(h) = &self.hunt {
            Some(SPOTS[h.star])
        } else if self.hovered && !self.drag {
            Some(self.mouse)
        } else {
            self.attention
        };
        let (cx, cy) = if self.game.is_some() {
            (202., 70.)
        } else if self.clock.visible() && self.hunt.is_none() {
            (95., 89.)
        } else {
            (124., 126.)
        };
        self.motion.step(
            dt,
            self.pet.sleeping,
            self.drag,
            gaze.map(|(x, y)| {
                (
                    ((x - cx) / 70.).clamp(-1., 1.),
                    ((y - cy) / 60.).clamp(-1., 1.),
                )
            }),
        );
        if self.panel_open {
            if let Some(h) = self.hunt.as_mut() {
                h.end += dt;
            }
            return;
        }
        if self.hunt.as_ref().is_some_and(|h| self.motion.t >= h.end) {
            self.hunt = None;
            self.motion.play(G::Yawn)
        }
        if !self.paused {
            if let Some(g) = &mut self.game {
                g.step(
                    dt,
                    self.right as i8 as f64 - self.left as i8 as f64,
                    &mut self.rng,
                );
                if g.left <= 0. {
                    self.pet.game_result(g.id, g.score);
                    self.dirty = true;
                    self.game = None;

                    self.motion.play(G::Celebrate);
                }
            }
        }
    }
    fn care(&mut self, k: Care) {
        if self.pet.sleeping && k == Care::Pet {
            self.pet.care(Care::Sleep);
            self.motion.play(G::Stretch);
            return;
        }
        if k == Care::Pet && self.last_pet.is_some_and(|t| self.motion.t - t < 0.40) {
            self.last_pet = None;
            self.motion.play(G::Leap);
            return;
        }
        self.last_pet = (k == Care::Pet).then_some(self.motion.t);
        let old = self.pet.daily[0];
        self.pet.care(k);
        if k == Care::Sleep {
            self.motion.gesture = None;
            if !self.pet.sleeping {
                self.motion.play(G::Stretch)
            }
        } else if self.pet.daily[0] > old || k == Care::Pet {
            self.motion.play(match k {
                Care::Pet => G::Rub,
                Care::Play => G::Yarn,
                Care::Feed => G::Snack,
                Care::Wash => G::Bath,
                Care::Sleep => unreachable!(),
            })
        } else if !self.pet.sleeping {
            self.motion.play(G::Yawn)
        }
    }
    pub fn hit(&mut self, a: Action) {
        let before = self.pet.clone();

        match a {
            Action::Star => {
                if let Some(h) = &mut self.hunt {
                    h.caught += 1;
                    if h.caught == 5 {
                        self.hunt = None;
                        self.pet.hunt_reward();
                        self.motion.play(G::Celebrate)
                    } else {
                        h.star = (h.star + 1 + self.rng.next() as usize % (SPOTS.len() - 1))
                            % SPOTS.len()
                    }
                }
            }
            Action::Care(k) => self.care(k),
            Action::Trick(g) => self.motion.play(g),
            Action::Wear(i) => {
                self.pet.wear(i);
                if self.pet.hat != before.hat {
                    self.motion.play(G::Rub)
                }
            }
            Action::Trip(i) => {
                self.pet.start_trip(i, self.now);
                if self.pet.trip != before.trip {
                    self.motion.play(G::Wave)
                }
            }
            Action::Unpack => {
                self.pet.unpack(self.now, self.rng.next());
                if self.pet.trip != before.trip {
                    self.motion.play(G::Celebrate)
                }
            }
            Action::Claim => {
                for i in 0..3 {
                    if self.pet.ready(i) {
                        self.pet.claim(i);
                        self.motion.play(G::Celebrate)
                    }
                }
            }
            Action::Start(i) => {
                self.motion.gesture = None;
                self.paused = false;
                self.last_pet = None;
                if i == 3 {
                    self.hunt = Some(Hunt {
                        star: self.rng.next() as usize % SPOTS.len(),
                        caught: 0,
                        end: self.motion.t + 12.,
                    })
                } else {
                    self.game = Some(Game::new(i, &mut self.rng))
                }
            }
            Action::Stop => {
                self.hunt = None;
                self.game = None;
                self.paused = false;
                self.left = false;
                self.right = false;
            }
            Action::Pause => self.paused = !self.paused,
            Action::Board => {
                if !self.paused {
                    if let Some(g) = &mut self.game {
                        g.click(self.mouse.0, self.mouse.1, &mut self.rng)
                    }
                }
            }
            Action::ToggleFocus => self.pet.focus_toggle(self.now),
            Action::Focus(minutes) => {
                if (1..=120).contains(&minutes) {
                    if FOCUS_TIMES.contains(&minutes) {
                        self.pet.focus_minutes = minutes;
                    }
                    self.motion.gesture = None;
                    self.last_pet = None;
                    self.pet.focus = Some(Focus {
                        minutes,
                        until: self.now + minutes as u64 * 60,
                        paused: 0,
                    });
                }
            }
            Action::Cancel => {
                self.pet.focus = None;
            }
            Action::Top => self.pet.top = true,
            Action::Quiet => {
                self.pet.quiet = !self.pet.quiet;
                self.follow = false;
                self.perch_request = false;
                self.attention = None;
            }
            Action::Hotkeys => self.pet.hotkeys = !self.pet.hotkeys,
            Action::Follow | Action::Perch if self.pet.quiet => (),
            Action::Roam => {
                self.pet.walk = !self.pet.walk;
                self.follow = false;
            }
            Action::Follow => {
                self.follow = !self.follow;
                if self.follow {
                    self.pet.walk = true;
                }
            }
            Action::Perch => {
                self.perch_request = true;
                self.follow = false;
            }
            Action::Resize(delta) => {
                self.pet.size = (self.pet.size as i32 + delta).clamp(0, 2) as usize
            }
            Action::Tasks => {
                self.panel_open = !self.panel_open;
                self.last_pet = None;
            }
            Action::Quit => self.quit = true,
        }
        self.dirty |= before != self.pet;
    }
    pub fn button(&self, button: u32) -> Option<Action> {
        if button == 3 {
            return Some(Action::Tasks);
        }
        if self.panel_open {
            return None;
        }
        if self.game.is_some() || self.hunt.is_some() {
            return match button {
                1 if self.game.is_some() => Some(Action::Board),
                1 => self.hunt.as_ref().and_then(|h| {
                    let (x, y) = SPOTS[h.star];
                    ((self.mouse.0 - x).hypot(self.mouse.1 - y) < 22.).then_some(Action::Star)
                }),
                _ => None,
            };
        }
        if button == 1 && self.clock.on_case(self.mouse) {
            return (self.pet.focus.is_some() && self.clock.on_button(self.mouse))
                .then_some(Action::ToggleFocus);
        }
        match button {
            1 => Some(Action::Care(Care::Pet)),
            2 => Some(Action::Trick(G::Wave)),

            _ => None,
        }
    }
    // Single-key actions only come from the pet window.
    pub fn key(&self, k: u32, ctrl: bool) -> Option<Action> {
        let ch = char::from_u32(k)?.to_ascii_lowercase();
        if ctrl {
            if ch == 'w' && self.panel_open {
                return Some(Action::Tasks);
            }
            return (ch == 'q').then_some(Action::Quit);
        }
        if self.panel_open {
            return (k == 0xff1b).then_some(Action::Tasks);
        }
        if k == 0xff1b {
            return Some(
                if self.game.is_none() && self.hunt.is_none() && self.pet.focus.is_some() {
                    Action::Cancel
                } else {
                    Action::Stop
                },
            );
        }
        if let Some(g) = &self.game {
            return match ch {
                ' ' if matches!(g.board, Board::Fishing { .. }) => Some(Action::Board),
                'p' => Some(Action::Pause),
                _ => None,
            };
        }
        if self.hunt.is_some() || self.drag {
            return None;
        }
        Some(match ch {
            'f' => Action::Care(Care::Feed),
            's' => Action::Care(Care::Sleep),
            'w' => Action::Care(Care::Wash),
            'p' => Action::Care(Care::Play),
            'g' => Action::Trick(G::Groom),
            'h' if !self.pet.sleeping
                && self.pet.focus.is_none()
                && self.motion.walk < 0.02
                && self.motion.perch < 0.02
                && self.motion.flight.is_none()
                && self.motion.cat.nap < 0.1
                && self.motion.cat.scratch.lift < 0.01
                && !matches!(self.motion.gesture, Some((G::Scratch(_), _))) =>
            {
                Action::Trick(G::Scratch(self.mouse.0 >= 124.))
            }
            'z' => Action::Trick(G::Yawn),
            'j' => Action::Trick(G::Leap),
            'v' => Action::Trick(G::Stretch),
            'a' => Action::Trick(G::Wave),
            '1'..='4' if self.pet.focus.is_none() => Action::Start((k - 49) as usize),
            '5'..='8' => Action::Focus(FOCUS_TIMES[(k - 53) as usize]),
            ' ' if self.pet.focus.is_some() => Action::ToggleFocus,
            'x' => Action::Cancel,
            't' => Action::Top,
            'q' => Action::Quiet,
            'm' => Action::Roam,
            'c' => Action::Follow,
            'e' => Action::Perch,
            '+' | '=' => Action::Resize(1),
            '-' => Action::Resize(-1),
            'b' | 'n' | 'l' => Action::Trip(match ch {
                'b' => 0,
                'n' => 1,
                _ => 2,
            }),
            'u' => Action::Unpack,
            'k' => Action::Claim,
            '0' => Action::Wear(0),
            _ if (0xffbe..=0xffc3).contains(&k) => Action::Wear((k - 0xffbd) as usize),
            _ => return None,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_unpinned_profiles_and_typing_t_cannot_unpin_the_cat() {
        let mut p = Pet::new(0, 1);
        p.top = false;
        let mut a = App::new(p, 0);
        assert!(a.pet.top);
        for _ in 0..3 {
            a.hit(a.key('t' as u32, false).unwrap());
            assert!(a.pet.top)
        }
    }
    #[test]
    fn tasks_require_a_right_click_and_never_change_cat_size() {
        let mut p = Pet::new(0, 1);
        p.folded = false;
        let mut a = App::new(p, 0);
        let original = a.dimensions();
        for button in [1, 1, 2, 3, 3, 1, 3, 3] {
            let open = a.panel_open;
            a.hit(a.button(button).unwrap());
            assert_eq!(a.panel_open, open ^ (button == 3));
            assert!(!a.pet.sleeping);
            a.tick(0.1, 0, 1);
            assert_eq!(a.dimensions(), original);
            assert!(a.game.is_none() && a.hunt.is_none());
        }
    }
    #[test]
    fn quiet_cancels_and_blocks_forced_movement() {
        let mut a = App::new(Pet::new(0, 0), 0);
        a.hit(Action::Follow);
        assert!(a.follow);
        a.hit(a.key(113, false).unwrap());
        a.hit(Action::Follow);
        a.hit(Action::Perch);
        assert!(a.pet.quiet && !a.follow && !a.perch_request);
        a.hit(Action::Quiet);
        a.hit(Action::Follow);
        assert!(a.follow);
    }
    #[test]
    fn only_explicit_keys_trigger_games() {
        let mut a = App::new(Pet::new(0, 1), 0);
        for _ in 0..2 {
            a.hit(Action::Care(Care::Pet))
        }
        assert_eq!(a.motion.gesture.unwrap().0, G::Leap);
        a.hit(a.key(52, false).unwrap());
        a.tick(13., 13, 1);
        assert!(a.hunt.is_none());
        assert_eq!(a.pet.daily[1], 0);
        a.hit(Action::Start(3));
        for _ in 0..6 {
            a.hit(Action::Star)
        }
        assert_eq!(a.pet.coins, 68);
        assert_eq!(a.pet.daily[1], 1);
    }
    #[test]
    fn game_pauses_and_pays_once() {
        let mut a = App::new(Pet::new(0, 1), 0);
        a.hit(Action::Start(0));
        a.hit(Action::Pause);
        a.tick(40., 40, 1);
        assert_eq!(a.game.as_ref().unwrap().left, 30.);
        a.hit(Action::Pause);
        a.tick(31., 71, 1);
        a.tick(1., 72, 1);
        assert_eq!(a.pet.daily[1], 1);
        assert_eq!(a.pet.coins, 65);
        assert!(a.game.is_none())
    }
}
