//! Feline routines. The same external cue can invite play, contact or a
//! request for space. Clocks here count active time, never time spent offline.
use crate::{
    game::Rng,
    motion::{beat, mix},
    pet::Pet,
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Needs {
    pub hour: u8,
    energy: u32,
    food: u32,
    clean: u32,
    comfort: f64,
}
impl Needs {
    pub fn new(p: &Pet, hour: u8) -> Self {
        Self {
            hour,
            energy: p.energy,
            food: p.food,
            clean: p.clean,
            comfort: (p.joy as f64 * 0.007 + p.daily[0].min(6) as f64 * 0.05).min(1.),
        }
    }
    fn lively(self) -> bool {
        matches!(self.hour,5..=8|17..=21)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Scene {
    pub idle: bool,
    pub seated: bool,
    pub hovered: bool,
    // Relative to the face in logical pixels, never saved.
    pub pointer: Option<(f64, f64)>,
    pub travel: f64,
    pub speed: f64,
    pub still: f64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    #[default]
    Free,
    Ears,
    Sniff,
    Blink,
    Bunt,
    Knead,
    Loaf,
    Doze,
    Wake,
    Ask,
    Lick,
    Wash,
    Yawn,
    Flick,
    Watch,
    Bat,
    Track,
    Search,
    Chin,
    Peek,
    Scratch,
}
use Activity::*;
impl Activity {
    pub fn name(self) -> &'static str {
        match self {
            Free => "歇一会儿",
            Ears => "竖耳观察",
            Sniff => "凑近嗅闻",
            Blink => "慢慢眨眼",
            Bunt => "用脸颊蹭你",
            Knead => "交替踩奶",
            Loaf => "收爪趴着",
            Doze => "蜷着打盹",
            Wake => "睡醒伸懒腰",
            Ask => "抬头讨食",
            Lick => "舔嘴巴",
            Wash => "舔爪洗脸",
            Yawn => "打哈欠",
            Flick => "甩尾，想独处",
            Watch => "守在窗沿张望",
            Bat => "伸爪轻拍",
            Track => "盯着爪边的动静",
            Search => "低头找刚才的目标",
            Chin => "仰头蹭下巴",
            Peek => "探头往窗下看",
            Scratch => "用后爪挠耳朵",
        }
    }
    fn duration(self) -> f64 {
        match self {
            Free => 0.,
            Ears => 1.15,
            Sniff => 1.4,
            Blink => 1.95,
            Bunt => 2.2,
            Knead => 4.45,
            Loaf => 7.,
            Doze => 22.,
            Wake => 2.8,
            Ask => 3.2,
            Lick => 1.85,
            Wash => 5.,
            Yawn => 2.25,
            Flick => 1.15,
            Watch => 3.5,
            Bat => 1.5,
            Track => 0.66,
            Search => 1.75,
            Chin => 2.9,
            Peek => 2.7,
            Scratch => crate::scratch::DURATION,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    Greet,
    Food,
    Leave,
    Zoom,
    Return,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan {
    Free,
    Stay,
    Go(Route),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Language {
    pub blink: f64,
    pub listen: f64,
    pub sniff: f64,
    pub bunt: f64,
    pub knead: f64,
    pub press: f64,
    pub loaf: f64,
    pub nap: f64,
    pub stretch: f64,
    pub ask: f64,
    pub mouth: f64,
    pub lick: f64,
    pub wash: f64,
    pub wipe: f64,
    pub yawn: f64,
    pub warn: f64,
    pub look: f64,
    pub reach: f64,
    pub ready: f64,
    pub chin: f64,
    pub peek: f64,
    pub scratch: crate::scratch::Pose,
    pub upright: f64,
}
impl Language {
    pub fn scratching(t: f64, side: f64) -> Self {
        let scratch = crate::scratch::Pose::at(t, side);
        Self {
            scratch,
            blink: beat(t, 0.33, 0.63, 2.42, 2.95),
            look: -0.25 * scratch.lean,
            ..Default::default()
        }
    }
    // Relax smoothly even when a new cue interrupts a movement mid-cycle.
    pub fn ease(&mut self, target: Self, dt: f64) {
        let k = 1. - (-18. * dt).exp();
        macro_rules! blend {($($x:ident),*)=>{$(self.$x=mix(self.$x,target.$x,k);)*}}
        let curl = 1. - (-3.4 * dt).exp();
        self.nap = mix(self.nap, target.nap, curl);
        self.loaf = mix(self.loaf, target.loaf, curl);
        self.scratch.ease(target.scratch, dt);
        blend!(
            blink, listen, sniff, bunt, knead, press, stretch, ask, mouth, lick, wash, wipe, yawn,
            warn, look, reach, ready, chin, peek, upright
        );
    }
}
#[derive(Clone, Copy)]
pub enum Cue {
    Pet(f64, bool),
    Fed,
    Played,
    Caught,
}

pub struct Instinct {
    rng: Rng,
    active: Activity,
    time: f64,
    duration: f64,
    pending: Option<Activity>,
    side: f64,
    social_wait: f64,
    food_wait: f64,
    rest_wait: f64,
    quiet: f64,
    solitude: f64,
    excitement: f64,
    touch: f64,
    strokes: f64,
    hover_time: f64,
    under_chin: f64,
    tease: f64,
    play_wait: f64,
    chin_wait: f64,
    peek_wait: f64,
    scratch_wait: f64,
    last_touch: f64,
    clock: f64,
    clean_gain: u32,
    sleep_gain: u32,
    settling: bool,
    lookout: f64,
}
impl Instinct {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng(seed ^ 0x8413_7d91),
            active: Free,
            time: 0.,
            duration: 0.,
            pending: None,
            side: 1.,
            social_wait: 2.5,
            food_wait: 3.,
            rest_wait: 10.,
            quiet: 0.,
            solitude: 0.,
            excitement: 0.,
            touch: 0.,
            strokes: 0.,
            hover_time: 0.,
            under_chin: 0.,
            tease: 0.,
            play_wait: 0.,
            chin_wait: 0.,
            peek_wait: 0.,
            scratch_wait: 16. + (seed % 15) as f64,
            last_touch: -30.,
            clock: 0.,
            clean_gain: 0,
            sleep_gain: 0,
            settling: false,
            lookout: 0.,
        }
    }
    fn rand(&mut self) -> f64 {
        self.rng.next() as f64 / u32::MAX as f64
    }
    pub fn activity(&self) -> Activity {
        self.active
    }
    pub fn cancel(&mut self) {
        self.active = Free;
        self.pending = None;
        self.settling = false;
        self.strokes = 0.;
        self.hover_time = 0.;
        self.touch = 0.;
        self.under_chin = 0.;
        self.tease = 0.;
        self.social_wait = self.social_wait.max(2.);
    }
    pub fn cue(&mut self, cue: Cue, t: f64) {
        self.active = Free;
        self.settling = false;
        self.pending = Some(match cue {
            Cue::Fed => {
                self.food_wait = 90.;
                self.settling = true;
                Lick
            }
            Cue::Played => {
                self.excitement += 1.;
                Wash
            }
            Cue::Caught => {
                self.excitement += 1.;
                Sniff
            }
            Cue::Pet(x, tail) => {
                self.side = if x < 0. { -1. } else { 1. };
                self.touch = (self.touch - (t - self.last_touch).max(0.) * 0.35).max(0.)
                    + if tail { 2.4 } else { 1. };
                self.last_touch = t;
                self.social_wait = 18.;
                if self.touch >= 3.35 || self.solitude > 0. {
                    Flick
                } else if self.touch >= 1.15 && !tail {
                    Knead
                } else if tail {
                    Ears
                } else {
                    Blink
                }
            }
        });
    }
    fn start(&mut self, a: Activity) {
        self.active = a;
        self.time = 0.;
        self.duration = a.duration();
        if a == Loaf {
            self.duration += self.rand() * 5.
        }
        if a == Doze {
            self.duration += self.rand() * 15.
        }
    }
    pub fn arrived(&mut self, r: Route) {
        match r {
            Route::Greet => self.start(Sniff),
            Route::Food => self.start(Ask),
            Route::Leave => {
                self.solitude = 10.;
                self.start(Ears)
            }
            Route::Zoom => self.start(Free),
            Route::Return => {
                self.excitement += 1.;
                self.start(Wash)
            }
        }
    }
    pub fn can_chase(&self, n: Needs) -> bool {
        self.solitude <= 0. && n.energy >= 15 && self.excitement < 2.35
    }
    pub fn apply(&mut self, p: &mut Pet) -> bool {
        let was = (p.energy, p.clean);
        p.energy = (p.energy + std::mem::take(&mut self.sleep_gain)).min(100);
        p.clean = (p.clean + std::mem::take(&mut self.clean_gain)).min(100);
        was != (p.energy, p.clean)
    }
    fn finish(&mut self, n: Needs, s: Scene) -> Plan {
        let next = match self.active {
            Flick => {
                self.touch = 0.;
                self.strokes = 0.;
                self.solitude = 12.;
                self.social_wait = 25.;
                self.start(Free);
                if !s.seated {
                    return Plan::Go(Route::Leave);
                }
                return Plan::Stay;
            }
            Sniff if self.excitement > 0.6 => {
                if self.excitement > 1.6 {
                    Wash
                } else {
                    Bat
                }
            }
            Sniff if s.pointer.is_some_and(|(x, y)| x.hypot(y) < 145.) => Bunt,
            Sniff => Blink,
            Bunt => {
                if s.hovered && n.comfort > 0.45 && !s.seated {
                    Knead
                } else {
                    Blink
                }
            }
            Track => {
                if Self::by_paw(s, self.side) {
                    Bat
                } else {
                    Search
                }
            }
            Bat => Search,
            Chin => Blink,
            Peek => Watch,
            Scratch => Ears,
            Knead => Loaf,
            Ask => Blink,
            Lick => Wash,
            Wash => {
                self.clean_gain += 3;
                if self.settling || n.energy < 42 || self.excitement > 1.4 {
                    Yawn
                } else {
                    Blink
                }
            }
            Yawn => {
                self.settling = true;
                Loaf
            }
            Loaf if self.settling || n.energy < 35 || self.quiet > 38. => Doze,
            Doze => Wake,
            Wake => {
                self.quiet = 0.;
                self.excitement = 0.;
                self.rest_wait = 45.;
                Free
            }
            Watch => {
                self.lookout = 5.;
                Free
            }
            _ => Free,
        };
        self.start(next);
        if next == Free {
            self.settling = false;
            self.rest_wait = self.rest_wait.max(6.);
        }
        Plan::Stay
    }
    fn by_paw(s: Scene, side: f64) -> bool {
        s.pointer
            .is_some_and(|(x, y)| (42.0..142.).contains(&(x * side)) && (24.0..130.).contains(&y))
    }
    pub fn decide(&mut self, dt: f64, n: Needs, s: Scene) -> Plan {
        self.clock += dt;
        self.food_wait -= dt;
        self.social_wait -= dt;
        self.rest_wait -= dt;
        self.solitude -= dt;
        self.lookout -= dt;
        self.play_wait -= dt;
        self.chin_wait -= dt;
        self.peek_wait -= dt;
        self.scratch_wait -= dt;
        self.excitement = (self.excitement - dt * 0.025).max(0.);
        self.quiet = if s.travel > 2. { 0. } else { self.quiet + dt };
        let (x, y) = s.pointer.unwrap_or((f64::INFINITY, 0.));
        let range = x.hypot(y);
        let near = range < 135.;
        let stroked = s.hovered && x.abs() < 75. && (-80.0..28.).contains(&y);
        if s.hovered {
            self.hover_time += dt;
            if stroked && self.hover_time > 0.08 && s.travel < 35. {
                self.strokes += s.travel;
            }
        } else {
            self.hover_time = 0.;
        }
        self.strokes = (self.strokes - 18. * dt).max(0.);
        if !s.seated && matches!(self.active, Watch | Peek) {
            self.start(Free);
        }
        // Don't carry standing poses into a leap. Pending cues wait until
        // all paws have landed or a window sill supports the kitten.
        if !s.idle && !s.seated {
            self.tease = 0.;
            self.under_chin = 0.;
            return Plan::Free;
        }
        if let Some(a) = self.pending.take() {
            if a == Sniff && x.is_finite() {
                self.side = x.signum()
            }
            self.start(if s.seated && matches!(a, Knead | Lick | Wash | Sniff) {
                Blink
            } else {
                a
            });
        }
        // Integrate small nearby strokes rather than reacting to a single
        // cursor warp. A sleeping, feeding or overstimulated cat opts out.
        let calm = self.solitude <= 0. && !self.settling;
        let receptive = calm && s.idle && matches!(self.active, Free | Ears | Blink | Bunt | Sniff);
        let gentle = s.travel < 28. && s.speed < 430.;
        let chin = s.hovered && x.abs() < 39. && (26.0..59.).contains(&y);
        let low = Self::by_paw(s, x.signum()) && x.abs() >= 64.;
        self.under_chin = if receptive && chin && gentle {
            (self.under_chin + s.travel - 9. * dt).max(0.)
        } else {
            0.
        };
        self.tease = if receptive && low && gentle {
            (self.tease + s.travel - 13. * dt).max(0.)
        } else {
            0.
        };
        if receptive && self.chin_wait <= 0. && self.under_chin > 23. {
            self.under_chin = 0.;
            self.strokes = 0.;
            self.chin_wait = 8.;
            self.social_wait = 12.;
            self.side = x.signum();
            self.start(Chin)
        } else if receptive
            && self.play_wait <= 0.
            && self.tease > 16.
            && n.energy >= 28
            && self.can_chase(n)
        {
            self.tease = 0.;
            self.play_wait = 8.;
            self.social_wait = 9.;
            self.side = x.signum();
            self.start(Track)
        } else if calm
            && s.seated
            && self.peek_wait <= 0.
            && matches!(self.active, Free | Watch)
            && (109.0..315.).contains(&y)
            && x.abs() < 143.
            && s.speed > 22.
            && s.still < 0.13
        {
            self.side = x.signum();
            self.peek_wait = 6.;
            self.start(Peek);
        }
        // Withdraw before the second tap if the 'prey' has escaped.
        if self.active == Bat && self.time > 0.6 && !Self::by_paw(s, self.side) {
            self.start(Search);
        }
        if self.active == Peek && self.time > 0.45 && (x.abs() > 220. || y < 73.) {
            self.start(Watch);
        }
        if self.active == Doze && near && (s.speed > 260. || s.hovered && self.hover_time < 0.1) {
            self.start(Wake);
        }
        if self.active == Loaf && near && s.speed > 165. {
            self.start(Ears)
        }
        if self.solitude <= 0. && self.strokes > 440. && self.active != Flick {
            self.start(Flick);
        } else if self.solitude <= 0.
            && self.strokes > 85.
            && matches!(self.active, Free | Blink | Bunt | Loaf | Sniff)
            && (s.idle || s.seated)
        {
            self.strokes = 0.;
            self.social_wait = 20.;
            self.side = x.signum();
            self.start(if s.seated { Bunt } else { Knead })
        }
        if self.active != Free {
            let old = self.time;
            self.time += dt;
            if self.active == Doze && (self.time / 5.) as u32 > (old / 5.) as u32 {
                self.sleep_gain += 1;
            }
            if self.time >= self.duration {
                return self.finish(n, s);
            }
            return Plan::Stay;
        }
        if self.solitude > 0. {
            return Plan::Stay;
        }
        if s.seated {
            if self.lookout <= 0. {
                self.start(Watch)
            }
            return Plan::Stay;
        }
        if self.clock < 2.4 {
            return Plan::Free;
        }
        if x.is_finite() {
            self.side = if x < 0. { -1. } else { 1. }
        }
        let quiet_near = near && (s.still > 0.75 || self.hover_time > 0.8);
        if self.food_wait <= 0. && n.food < 26 && s.still > 0.9 {
            self.food_wait = 85. + 45. * self.rand();
            if (150.0..650.).contains(&range) {
                return Plan::Go(Route::Food);
            }
            self.start(Ask)
        } else if self.rest_wait <= 0. && (n.energy < 24 || self.excitement > 2.25) {
            self.start(Yawn)
        } else if self.scratch_wait <= 0.
            && !s.hovered
            && !near
            && n.energy > 28
            && self.quiet < 32.
        {
            self.scratch_wait = 52. + self.rand() * 56.;
            self.side = if self.rand() < 0.5 { 1. } else { -1. };
            self.start(Scratch)
        } else if self.social_wait <= 0. && quiet_near {
            self.social_wait = 17. + 10. * self.rand();
            self.start(if s.hovered { Bunt } else { Sniff });
        } else if self.social_wait <= 0.
            && s.still > 2.
            && (144.0..460.).contains(&range)
            && n.comfort > 0.32
        {
            self.social_wait = 38. + 20. * self.rand();
            return Plan::Go(Route::Greet);
        } else if self.rest_wait <= 0. {
            self.rest_wait = 18. + self.rand() * 18.;
            if n.clean < 46 && self.quiet < 55. {
                self.start(Wash)
            } else if self.quiet > 24. && (!n.lively() || n.energy < 48) || self.quiet > 65. {
                self.settling = true;
                self.start(if n.comfort > 0.56 { Knead } else { Yawn })
            } else if n.lively() && n.energy > 48 && n.food > 30 && !s.hovered && self.rand() < 0.62
            {
                return Plan::Go(Route::Zoom);
            } else {
                let choose = self.rand();
                self.start(if choose < 0.5 { Blink } else { Ears })
            }
        } else {
            return Plan::Free;
        }
        Plan::Stay
    }
    pub fn pose(&self, visiting: bool) -> Language {
        let a = self.active;
        let t = self.time;
        let mut p = Language::default();
        let envelope = beat(t, 0., 0.28, self.duration - 0.3, self.duration);
        if visiting {
            p.upright = 1.
        }
        match a {
            Ears => {
                p.listen = envelope;
                p.look = self.side * envelope * 0.4;
            }
            Watch => {
                p.listen = envelope;
                p.look = (t * 1.8).sin() * envelope;
            }
            Sniff => {
                p.sniff = (0.75 + 0.25 * (t * 16.).sin()) * envelope;
                p.upright = if self.excitement > 0.6 { 0. } else { 0.6 };
                p.listen = envelope * 0.5;
            }
            Blink => {
                p.blink = beat(t, 0., 0.47, 0.9, 1.53);
                p.listen = 0.2 * envelope;
            }
            Bunt => {
                p.bunt = self.side * envelope * (0.65 - 0.35 * (t * 5.7).cos());
                p.blink = envelope;
                p.upright = envelope;
            }
            Knead => {
                p.knead = envelope;
                p.press = (TAU * 1.15 * t).sin() * envelope;
                p.blink = envelope * (0.89 + 0.11 * (t * 2.).cos());
            }
            Ask => {
                p.ask = envelope;
                p.mouth = beat(t, 0.35, 0.53, 0.81, 1.13) + beat(t, 1.83, 2.02, 2.2, 2.54);
                p.upright = envelope;
            }
            Lick => {
                let q = t % 0.61;
                p.lick = beat(q, 0.06, 0.21, 0.33, 0.54);
                p.blink = envelope * 0.55;
            }
            Wash => {
                p.wash = envelope;
                let q = t % 1.52;
                p.wipe = beat(q, 0.51, 0.93, 1., 1.45) * envelope;
                p.lick = beat(q, 0.06, 0.18, 0.31, 0.48) * envelope;
                p.blink = envelope;
            }
            Loaf => {
                p.loaf = 1.;
                p.blink = 0.5 + 0.16 * (t * 1.8).sin();
            }
            Doze => {
                p.nap = 1.;
                p.blink = 1.;
            }
            Wake => {
                p.stretch = beat(t, 0.18, 0.98, 1.84, 2.72);
                p.blink = beat(t, 0., 0.6, 1.8, 2.65);
            }
            Yawn => p.yawn = beat(t, 0.15, 0.85, 1.15, 1.88),
            Flick => {
                p.warn = envelope;
                p.look = -self.side * envelope;
            }
            Track => {
                p.listen = 0.85 * envelope;
                p.look = 0.95 * self.side * envelope;
                p.sniff = 0.62 * envelope;
            }
            Bat => {
                p.look = 0.8 * self.side * envelope;
                p.listen = 0.64 * envelope;
                p.ready = self.side * beat(t, 0., 0.21, 1.13, 1.49);
                p.reach = self.side
                    * (beat(t, 0.21, 0.37, 0.42, 0.71) + 0.78 * beat(t, 0.8, 0.93, 0.98, 1.22));
            }
            Search => {
                p.look = self.side * (0.57 + 0.36 * (t * 4.7).sin()) * envelope;
                p.sniff = (0.78 + 0.21 * (t * 14.).cos()) * envelope;
                p.listen = 0.42 * envelope;
            }
            Chin => {
                p.chin = (0.86 - 0.14 * (t * 5.4).cos()) * envelope;
                p.blink = envelope;
                p.bunt = self.side * 0.4 * (t * 3.7).sin() * envelope;
                p.upright = envelope;
            }
            Peek => {
                p.peek = self.side * beat(t, 0., 0.64, 1.98, 2.69);
                p.look = self.side * envelope;
                p.listen = 0.85 * envelope;
            }
            Scratch => return Language::scratching(t, self.side),
            Free => (),
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw::Canvas, kitten, motion::Motion};
    const DT: f64 = 1. / 60.;
    fn resting() -> Scene {
        Scene {
            idle: true,
            still: 20.,
            ..Default::default()
        }
    }
    #[test]
    fn after_a_meal_wash_before_sleep_and_wake_rested() {
        let mut p = Pet::new(100, 1);
        let mut cat = Instinct::new(61);
        cat.cue(Cue::Fed, 0.);
        let mut routine = Vec::new();
        for _ in 0..60 * 75 {
            cat.decide(DT, Needs::new(&p, 12), resting());
            cat.apply(&mut p);
            let a = cat.activity();
            if routine.last() != Some(&a) {
                routine.push(a);
            }
            if a == Wake {
                break;
            }
        }
        assert_eq!(routine, [Lick, Wash, Yawn, Loaf, Doze, Wake]);
        assert!(p.energy >= 80);
        assert_eq!(p.clean, 88);
        assert_eq!(p.daily, [0; 3]);
        assert_eq!((p.coins, p.xp), (60, 0));
    }
    #[test]
    fn petting_and_overstimulation_have_distinct_results() {
        let needs = Needs::new(&Pet::new(100, 1), 14);
        let mut cat = Instinct::new(31);
        let mut s = Scene {
            hovered: true,
            travel: 2.,
            pointer: Some((21., -29.)),
            ..resting()
        };
        for _ in 0..90 {
            cat.decide(DT, needs, s);
        }
        assert_eq!(cat.active, Knead);
        assert!(cat.pose(false).knead > 0.8);
        s.travel = 7.;
        for _ in 0..85 {
            cat.decide(DT, needs, s);
        }
        assert_eq!(cat.active, Flick);
        let mut leaves = 0;
        for _ in 0..130 {
            if cat.decide(DT, needs, s) == Plan::Go(Route::Leave) {
                leaves += 1
            }
        }
        assert_eq!(leaves, 1);
        assert!(!cat.can_chase(needs));
    }
    #[test]
    fn a_nearby_motion_wakes_a_nap_but_distant_motion_does_not() {
        let n = Needs::new(&Pet::new(0, 1), 13);
        let mut cat = Instinct::new(1);
        cat.start(Doze);
        for dx in [460., 60.] {
            cat.decide(
                DT,
                n,
                Scene {
                    pointer: Some((dx, 12.)),
                    speed: 420.,
                    ..resting()
                },
            );
            assert_eq!(cat.activity(), if dx > 135. { Doze } else { Wake });
        }
    }
    #[test]
    fn different_needs_change_decisions() {
        let mut p = Pet::new(1, 1);
        let mut cat = Instinct::new(48);
        cat.clock = 12.;
        cat.food_wait = 0.;
        cat.rest_wait = 0.;
        let s = Scene {
            pointer: Some((245., 15.)),
            ..resting()
        };
        p.food = 10;
        assert_eq!(cat.decide(DT, Needs::new(&p, 7), s), Plan::Go(Route::Food));
        cat.arrived(Route::Food);
        assert_eq!(cat.activity(), Ask);
        cat.cancel();
        p.energy = 8;
        cat.decide(DT, Needs::new(&p, 7), s);
        assert_eq!(cat.activity(), Yawn);
        assert!(!cat.can_chase(Needs::new(&p, 7)));
        assert!(Needs::new(&p, 7).lively() && !Needs::new(&p, 13).lively());
    }
    #[test]
    fn additional_poses_fit_the_window() {
        let c = Canvas::new(248, 248);
        let mut m = Motion::default();
        let mut cat = Instinct::new(1);
        for a in [
            Ears, Sniff, Blink, Bunt, Knead, Loaf, Doze, Wake, Ask, Lick, Wash, Yawn, Flick, Watch,
            Bat, Chin, Track, Search, Scratch, Peek,
        ] {
            cat.start(a);
            for i in 0..40 {
                cat.side = if i < 20 { -1. } else { 1. };
                cat.time = cat.duration * (i % 20) as f64 / 20.;
                m.t += 0.13;
                m.cat = cat.pose(false);
                if matches!(a, Watch | Peek) {
                    m.perch = 1.
                } else {
                    m.perch = 0.
                }
                m.gaze = (cat.side, -0.5);
                c.clear();
                kitten::cat(&c, 124., 230., 1., &m, 6);
                assert!(c.edge_is_clear(), "{a:?} frame {i}");
            }
        }
    }
    #[test]
    #[ignore = "export a montage of the new behavior clips to NUOMI_FRAMES"]
    fn routines() {
        let dir = std::env::var("NUOMI_FRAMES").unwrap();
        let mut cats = [Instinct::new(1), Instinct::new(2), Instinct::new(3)];
        let mut poses: [Motion; 3] = std::array::from_fn(|_| Motion::default());
        let c = Canvas::new(744, 238);
        for i in 0..360 {
            let t = i as f64 / 30.;
            let sequences: [&[(f64, Activity)]; 3] = [
                &[
                    (0., Ears),
                    (1.2, Sniff),
                    (2.7, Bunt),
                    (5., Knead),
                    (9.5, Blink),
                    (11.5, Free),
                ],
                &[(0., Ask), (3.3, Lick), (5.2, Wash), (10.3, Blink)],
                &[
                    (0., Yawn),
                    (2.3, Loaf),
                    (4.7, Doze),
                    (8.9, Wake),
                    (11.8, Free),
                ],
            ];
            for (k, seq) in sequences.into_iter().enumerate() {
                let x = k as f64 * 248.;
                let (bg, ground) = [
                    (0xd6e7df, 0xbad7d1),
                    (0xffe7c5, 0xf2cba1),
                    (0xd6e3f0, 0xb3cedd),
                ][k];
                c.rect(x, 0., 248., 238., 0., bg);
                c.save();
                c.round(x, 0., 248., 238., 0.);
                c.clip();
                c.ellipse(x + 124., 252., 231., 66., ground);
                let &(start, a) = seq.iter().rev().find(|(q, _)| *q <= t).unwrap();
                let cat = &mut cats[k];
                let m = &mut poses[k];
                if a != cat.active {
                    cat.start(a)
                }
                cat.time = t - start;
                cat.side = if k == 0 { -1. } else { 1. };
                m.step(1. / 30., false, false, None);
                m.cat.ease(cat.pose(false), 1. / 30.);
                kitten::cat(&c, x + 124., 216., 1., m, 1);
                c.restore();
            }
            c.png(&format!("{dir}/habits{i:03}.png"));
        }
    }
    #[test]
    fn approach_and_withdrawal_change_the_tap() {
        for side in [-1., 1.] {
            let n = Needs::new(&Pet::new(100, 1), 12);
            let mut cat = Instinct::new(121);
            let near = Scene {
                pointer: Some((95. * side, 74.)),
                speed: 96.,
                travel: 1.6,
                still: 0.,
                ..resting()
            };
            for _ in 0..29 {
                cat.decide(DT, n, near);
            }
            assert_eq!(cat.active, Track);
            let mut withdrawn = cat;
            for _ in 0..40 {
                withdrawn.decide(DT, n, resting());
            }
            assert_eq!(withdrawn.active, Search);
            assert_eq!(withdrawn.pose(false).reach, 0.);
            let mut cat = Instinct::new(121);
            for _ in 0..76 {
                cat.decide(DT, n, near);
            }
            assert_eq!(cat.active, Bat);
            assert!(cat.pose(false).reach * side > 0.7);
            for _ in 0..22 {
                cat.decide(DT, n, resting());
            }
            assert_eq!(cat.active, Search);
            assert!(cat.play_wait > 0.);
        }
    }
    #[test]
    fn chin_and_ledge_have_distinct_responses() {
        let mut p = Pet::new(100, 1);
        let n = Needs::new(&p, 12);
        let mut cat = Instinct::new(55);
        let rub = Scene {
            pointer: Some((5., 39.)),
            hovered: true,
            speed: 90.,
            travel: 1.5,
            still: 0.,
            ..resting()
        };
        for _ in 0..57 {
            cat.decide(DT, n, rub);
        }
        assert_eq!(cat.active, Chin);
        assert!(cat.pose(false).blink > 0.9 && cat.pose(false).chin > 0.6);
        cat.cancel();
        let below = Scene {
            seated: true,
            idle: false,
            hovered: false,
            pointer: Some((-27., 152.)),
            ..rub
        };
        for _ in 0..58 {
            cat.decide(DT, n, below);
        }
        assert_eq!(cat.active, Peek);
        assert!(cat.pose(false).peek < -0.95);
        cat.decide(DT, n, resting());
        assert_eq!(cat.active, Free);
        assert!(!cat.apply(&mut p));
        cat.scratch_wait = 0.;
        cat.clock = 5.;
        cat.decide(DT, n, resting());
        assert_eq!(cat.active, Scratch);
    }
    #[test]
    fn no_tapping_during_sleep_or_when_tired() {
        for tired in [true, false] {
            let mut p = Pet::new(100, 1);
            let mut cat = Instinct::new(21);
            if tired {
                p.energy = 10;
            } else {
                cat.start(Doze);
            }
            for _ in 0..100 {
                cat.decide(
                    DT,
                    Needs::new(&p, 12),
                    Scene {
                        pointer: Some((89., 72.)),
                        speed: 95.,
                        travel: 1.6,
                        still: 0.,
                        ..resting()
                    },
                );
                assert!(!matches!(cat.active, Track | Bat));
            }
        }
    }
    #[test]
    #[ignore = "render the interaction poses to NUOMI_FRAMES"]
    fn encounters() {
        let dir = std::env::var("NUOMI_FRAMES").unwrap();
        let mut cats: [Instinct; 3] = std::array::from_fn(|i| Instinct::new(43 + i as u64));
        let mut poses: [Motion; 3] = std::array::from_fn(|_| Motion::default());
        let c = Canvas::new(744, 238);
        for frame in 0..234 {
            let t = frame as f64 / 30.;
            for (k, sequence) in [
                &[
                    (0., Track),
                    (0.66, Bat),
                    (2.16, Search),
                    (4., Scratch),
                    (4. + crate::scratch::DURATION, Free),
                ][..],
                &[(0., Chin), (2.9, Blink), (4.9, Free)][..],
                &[(0., Watch), (1.15, Peek), (3.85, Watch)][..],
            ]
            .into_iter()
            .enumerate()
            {
                let x = k as f64 * 248.;
                let (bg, fg) = [
                    (0xd6e7df, 0xbad7d1),
                    (0xffe7c5, 0xf2cba1),
                    (0xd6e3f0, 0xb3cedd),
                ][k];
                c.rect(x, 0., 248., 238., 0., bg);
                c.save();
                c.round(x, 0., 248., 238., 0.);
                c.clip();
                if k == 2 {
                    c.rect(x + 8., 184., 232., 92., 12., 0xfff8ec);
                    c.line(x + 8., 211., x + 240., 211., 0xe4d8c6, 1.5);
                    for j in 0..3 {
                        c.dot(
                            x + 24. + 14. * j as f64,
                            198.,
                            4.,
                            [0xf69280, 0xebc066, 0x6bb69c][j],
                        );
                    }
                } else {
                    c.ellipse(x + 124., 252., 231., 66., fg);
                }
                let &(start, act) = sequence.iter().rev().find(|(q, _)| *q <= t).unwrap();
                let a = &mut cats[k];
                if a.active != act {
                    a.start(act);
                }
                a.side = if k == 1 || act == Scratch { -1. } else { 1. };
                a.time = t - start;
                let m = &mut poses[k];
                if k == 2 {
                    m.perch = 1.;
                }
                if k == 1 && frame == 147 {
                    m.play(crate::motion::Gesture::Wave);
                }
                let look = match act {
                    Track | Bat | Search => Some((1., 0.9)),
                    Peek => Some((0.7, 1.)),
                    _ => None,
                };
                m.step(1. / 30., false, false, look);
                m.cat.ease(a.pose(false), 1. / 30.);
                kitten::cat(&c, x + 124., if k == 2 { 184. } else { 216. }, 1., m, 1);
                c.restore();
            }
            c.png(&format!("{dir}/encounter{frame:03}.png"));
        }
    }
}
