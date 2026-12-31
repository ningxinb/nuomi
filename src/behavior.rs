//! The controller uses paw contact positions in desktop coordinates, not the
//! origin of the transparent GTK window. It is independent of X11 and testable.
use crate::{
    game::Rng,
    instinct::{Activity, Cue, Instinct, Needs, Plan, Route, Scene},
    motion::{beat, mix, smooth, Motion},
};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn plus(self, p: Self) -> Self {
        Self::new(self.x + p.x, self.y + p.y)
    }
    fn minus(self, p: Self) -> Self {
        Self::new(self.x - p.x, self.y - p.y)
    }
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }
    fn norm(self) -> f64 {
        self.x.hypot(self.y)
    }
    fn unit(self) -> Self {
        self.mul(1. / self.norm().max(0.01))
    }
    fn distance(self, p: Self) -> f64 {
        self.minus(p).norm()
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub scale: f64,
}
impl Field {
    pub fn clamp(self, p: Point) -> Point {
        Point::new(
            p.x.clamp(self.left, self.right),
            p.y.clamp(self.top, self.bottom),
        )
    }
    fn contains(self, p: Point) -> bool {
        p.x >= self.left - 124. * self.scale
            && p.x <= self.right + 124. * self.scale
            && p.y >= self.top - 230. * self.scale
            && p.y <= self.bottom + 18. * self.scale
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    pub window: u64,
    pub lo: f64,
    pub hi: f64,
    pub y: f64,
    pub lower: bool,
}
#[derive(Clone, Copy, Debug)]
struct Seat {
    id: u64,
    lower: bool,
    u: f64,
}
impl Seat {
    fn locate(self, edges: &[Ledge], pos: Point) -> Option<Point> {
        edges
            .iter()
            .filter(|e| e.window == self.id && e.lower == self.lower)
            .map(|e| Point::new(mix(e.lo, e.hi, self.u), e.y))
            .min_by(|a, b| a.distance(pos).total_cmp(&b.distance(pos)))
    }
}
#[derive(Clone, Copy, Debug)]
struct Jump {
    start: Point,
    end: Point,
    seat: Option<Seat>,
    elapsed: f64,
    ascent: f64,
    duration: f64,
    gravity: f64,
    correction: Point,
}
impl Jump {
    fn new(start: Point, end: Point, seat: Option<Seat>, field: Field) -> Self {
        let top = start.y.min(end.y);
        let peak = (top - (55. * field.scale + 0.1 * (end.x - start.x).abs())).max(field.top);
        let up = (start.y - peak).max(0.).sqrt();
        let down = (end.y - peak).max(0.).sqrt();
        let flight = ((up + down) * (2. / (2450. * field.scale)).sqrt())
            .max(0.38)
            .max((end.x - start.x).abs() / (650. * field.scale));
        let fac = (up + down) / flight;
        Self {
            start,
            end,
            seat,
            elapsed: -0.32,
            ascent: up / fac.max(0.01),
            duration: flight,
            gravity: 2. * fac * fac,
            correction: Point::default(),
        }
    }
    fn at(&self, t: f64) -> Point {
        if t >= self.duration {
            return self.end.plus(self.correction);
        }
        let t = t.clamp(0., self.duration);
        Point::new(
            mix(self.start.x, self.end.x, t / self.duration),
            self.start.y + self.gravity * t * (t * 0.5 - self.ascent),
        )
        .plus(self.correction.mul(smooth(t / self.duration)))
    }
}
#[derive(Clone, Copy, Debug)]
enum Mode {
    Idle(f64),
    Walk(Point),
    Route(Route, Point),
    Inspect(f64),
    Stalk(f64),
    Chase,
    Pounce(Jump),
    Approach(Seat),
    Jump(Jump),
    Lounge(Seat, f64),
}

// Complete an about-turn on the ground, before loading the hind legs.
fn ready_to_launch(m: &mut Motion, dx: f64) -> bool {
    m.aim(dx);
    if dx.abs() > 8. && dx * m.facing < 0. {
        if m.walk > 0. {
            return false;
        }
        m.facing = dx.signum();
    }
    true
}

pub struct Brain {
    pub pos: Point,
    pub instinct: Instinct,
    velocity: Point,
    mode: Mode,
    rng: Rng,
    quiet: f64,
    cursor: Option<Point>,
    still: f64,
    edge_delay: f64,
    chase_delay: f64,
    roams: u32,
    mouse_speed: Point,
    last_window: Option<u64>,
    transfers: u8,
    pounce_delay: f64,
}
impl Brain {
    pub fn new(pos: Point, seed: u64) -> Self {
        Self {
            pos,
            instinct: Instinct::new(seed),
            velocity: Point::default(),
            mode: Mode::Idle(3.2),
            rng: Rng(seed),
            quiet: 0.7,
            cursor: None,
            still: 99.,
            edge_delay: 7.,
            chase_delay: 0.,
            roams: 0,
            mouse_speed: Point::default(),
            last_window: None,
            transfers: 0,
            pounce_delay: 0.,
        }
    }
    fn random(&mut self) -> f64 {
        self.rng.next() as f64 / u32::MAX as f64
    }
    pub fn reset(&mut self, pos: Point) {
        self.pos = pos;
        self.velocity = Point::default();
        self.mode = Mode::Idle(3.5);
        self.quiet = 1.2;
        self.still = 99.;
        self.cursor = None;
        self.mouse_speed = Point::default();
        self.transfers = 0;
        self.last_window = None;
        self.edge_delay = self.edge_delay.max(4.);
    }
    pub fn activity(&self) -> &'static str {
        if self.instinct.activity() != Activity::Free
            && (self.seated() || matches!(self.mode, Mode::Idle(_)))
        {
            return self.instinct.activity().name();
        }
        match self.mode {
            Mode::Idle(_) => "坐着休息",
            Mode::Inspect(_) => "低头嗅闻",
            Mode::Walk(_) => "巡视领地",
            Mode::Stalk(_) => "伏低潜行",
            Mode::Chase => "追逐光标",
            Mode::Pounce(_) => "扑向光标",
            Mode::Approach(_) => "找落脚点",
            Mode::Jump(_) => "蹬腿跳跃",
            Mode::Lounge(..) => "趴在窗沿",
            Mode::Route(Route::Leave, _) => "走开独处",
            Mode::Route(Route::Greet, _) => "竖尾靠近",
            Mode::Route(Route::Food, _) => "过来讨食",
            Mode::Route(Route::Zoom | Route::Return, _) => "兴奋奔跑",
        }
    }
    pub fn seated(&self) -> bool {
        matches!(self.mode, Mode::Lounge(..))
    }
    pub fn pouncing(&self) -> bool {
        matches!(self.mode, Mode::Pounce(j) if j.elapsed >= 0.)
    }
    // The idle branch only reads the window list when choosing a jump.
    // Include one full simulation step of look-ahead for both timers.
    pub fn choosing_ledge(&self) -> bool {
        matches!(self.mode, Mode::Idle(t) if t <= 0.07) && self.edge_delay <= 0.07
    }
    pub fn watching(&self) -> bool {
        matches!(
            self.mode,
            Mode::Lounge(..) | Mode::Approach(_) | Mode::Jump(_)
        )
    }
    pub fn look(&self) -> Option<Point> {
        match self.mode {
            Mode::Jump(j) => Some(j.end),
            Mode::Pounce(j) => self.cursor.or(Some(j.end)),
            Mode::Inspect(_) => Some(Point::new(self.pos.x, self.pos.y + 40.)),
            Mode::Idle(_)
                if !matches!(
                    self.instinct.activity(),
                    Activity::Free | Activity::Loaf | Activity::Doze
                ) =>
            {
                self.cursor
            }
            Mode::Route(Route::Leave | Route::Zoom | Route::Return, p) => Some(p),
            Mode::Idle(_) | Mode::Walk(_) if self.still > 1.45 => None,
            _ => self.cursor,
        }
    }
    fn route(&mut self, r: Route, f: Field, facing: f64) {
        let side = if self.pos.x < (f.left + f.right) * 0.5 {
            1.
        } else {
            -1.
        };
        let dest = match r {
            Route::Greet | Route::Food => {
                let Some(p) = self.cursor else { return };
                // Leave the user enough room to use the pointer while greeting.
                let mut sign = (self.pos.x - p.x).signum();
                if !(f.left..=f.right).contains(&(p.x + sign * 111. * f.scale)) {
                    sign = -sign;
                }
                Point::new(p.x + sign * 111. * f.scale, p.y + 102. * f.scale)
            }
            Route::Leave => {
                let sign = self.cursor.map_or(side, |p| (self.pos.x - p.x).signum());
                let x = self.pos.x + sign * 180. * f.scale;
                let x = if (f.left..=f.right).contains(&x) {
                    x
                } else {
                    self.pos.x + side * 190. * f.scale
                };
                Point::new(x, self.pos.y - 32. * f.scale)
            }
            Route::Zoom | Route::Return => {
                let sign = if r == Route::Return {
                    -facing.signum()
                } else {
                    side
                };
                let dx = (265. + self.random() * 230.) * f.scale;
                let dy = (self.random() - 0.5) * 150. * f.scale;
                self.pos.plus(Point::new(sign * dx, dy))
            }
        };
        self.mode = Mode::Route(r, f.clamp(dest));
    }
    fn target(&self, p: Point, f: Field) -> Point {
        let chest = self.pos.plus(Point::new(0., -90. * f.scale));
        f.clamp(
            p.minus(p.minus(chest).unit().mul(127. * f.scale))
                .plus(Point::new(0., 90. * f.scale)),
        )
    }
    fn curl_up(&mut self, edges: &[Ledge], field: Field, force: bool) {
        if let Mode::Lounge(seat, _) = self.mode {
            if !self.transfer(seat, edges, field, true) {
                self.ground(field);
            }
            return;
        }
        self.transfers = 0;
        self.last_window = None;
        let Some(edge) = edges.iter().min_by(|a, b| {
            // Prefer the closest visible top. Long approaches should be rare.
            let cost = |e: &Ledge| {
                (e.lo - self.pos.x).max(0.)
                    + (self.pos.x - e.hi).max(0.)
                    + (e.y - self.pos.y).abs() * 0.22
                    + if e.lower { 2400. } else { 0. }
            };
            cost(a).total_cmp(&cost(b))
        }) else {
            if force {
                // No ledge fits. Drop to the work-area floor instead.
                self.jump(Point::new(self.pos.x, field.bottom), None, field);
            }
            return;
        };
        let u = 0.16 + 0.68 * self.random();
        self.mode = Mode::Approach(Seat {
            id: edge.window,
            lower: edge.lower,
            u,
        });
        self.quiet = 0.;
        self.edge_delay = 32. + self.random() * 20.;
    }
    // Pick a reachable, exposed segment on another window. The cat
    // launches from its current seat without walking across the gap.
    fn transfer(&mut self, from: Seat, edges: &[Ledge], f: Field, manual: bool) -> bool {
        if !manual && self.transfers >= 2 {
            return false;
        }
        let next = edges
            .iter()
            .filter(|e| e.window != from.id)
            .filter(|e| manual || Some(e.window) != self.last_window)
            .filter_map(|e| {
                let x = mix(self.pos.x.clamp(e.lo, e.hi), (e.lo + e.hi) * 0.5, 0.26);
                let p = Point::new(x, e.y);
                let delta = p.minus(self.pos).mul(1. / f.scale);
                if delta.norm() < 110.
                    || delta.norm() > 640.
                    || delta.y.abs() > 420.
                    || p.y.min(self.pos.y) < f.top + 12. * f.scale
                {
                    return None;
                }
                let score = delta.norm()
                    + (delta.y.abs() - 110.).abs() * 0.35
                    + if e.lower { 320. } else { 0. };
                let seat = Seat {
                    id: e.window,
                    lower: e.lower,
                    u: (x - e.lo) / (e.hi - e.lo).max(0.01),
                };
                Some((score, p, seat))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, p, seat)) = next {
            self.last_window = Some(from.id);
            self.transfers = self.transfers.saturating_add(1);
            self.jump(p, Some(seat), f);
            true
        } else {
            false
        }
    }
    fn spring(&mut self, p: Point, f: Field, facing: f64) -> bool {
        let diff = p.minus(self.pos).mul(1. / f.scale);
        if self.mouse_speed.norm() > 155. * f.scale
            || self.still > 1.05
            || self.pounce_delay > 0.
            || diff.x * facing < 128.
            || diff.x.abs() > 282.
            || diff.y.abs() > 202.
        {
            return false;
        }
        // Aim just ahead of the pointer. Once committed the trajectory is
        // ballistic, so a quick change in direction can dodge the pounce.
        let lead = self.mouse_speed.mul(0.12);
        let aim = p.plus(lead.mul((32. * f.scale / lead.norm().max(1.)).min(1.)));
        let goal = aim.plus(Point::new(-100. * f.scale * facing.signum(), 11. * f.scale));
        let end = f.clamp(goal);
        if end.distance(goal) > 35. * f.scale || (end.x - self.pos.x) * facing < 22. * f.scale {
            return false;
        }
        let mut j = Jump::new(self.pos, end, None, f);
        j.elapsed = -0.26;
        self.mode = Mode::Pounce(j);
        self.pounce_delay = 4.5;
        true
    }
    fn pounce(&mut self, mut j: Jump, dt: f64, f: Field, m: &mut Motion) {
        j.elapsed += dt;
        let t = j.elapsed;
        let after = t - j.duration;
        self.mode = Mode::Pounce(j);
        if t < 0. {
            m.stalk = 1.;
            m.wiggle = beat(t, -0.26, -0.21, -0.09, 0.) * (t * 40.).sin();
            m.crouch = beat(t, -0.26, -0.16, -0.08, 0.);
        } else if after < 0. {
            let q = t / j.duration;
            self.pos = f.clamp(j.at(t));
            m.in_flight(q, j.ascent / j.duration);
            m.stalk = 1. - smooth(q * 3.);
            m.pounce = smooth(q * 3.);
        } else {
            if after < dt {
                m.land()
            }
            // Forepaws touch first. Absorb the landing and rock back onto
            // the hind feet to leave the user's target clear.
            let recoil = smooth((after - 0.13) / 0.34);
            self.pos = f.clamp(
                j.end
                    .plus(Point::new(-m.facing.signum() * 27. * f.scale * recoil, 0.)),
            );
            m.pounce = 1. - recoil;
            m.stalk = beat(after, 0., 0.11, 0.30, 0.59);
            if after >= 0.59 {
                self.chase_delay = 1.25;
                self.quiet = 0.3;
                self.mode = Mode::Idle(2.2);
            }
        }
    }
    fn jump(&mut self, end: Point, seat: Option<Seat>, field: Field) {
        self.velocity = Point::default();
        self.mode = Mode::Jump(Jump::new(self.pos, field.clamp(end), seat, field));
    }
    fn ground(&mut self, f: Field) {
        let dx = if self.pos.x > (f.left + f.right) / 2. {
            -105.
        } else {
            105.
        };
        self.jump(Point::new(self.pos.x + dx * f.scale, f.bottom), None, f)
    }
    // Braking distance v²/2a determines how soon to slow down. Reverse
    // directions by planting the paws before turning through a front view.
    pub(crate) fn approach(
        &mut self,
        goal: Point,
        cruise: f64,
        dt: f64,
        f: Field,
        m: &mut Motion,
    ) -> bool {
        let offset = goal.minus(self.pos);
        m.aim(offset.x);
        let dist = offset.norm();
        let accel = (if cruise > 150. { 1020. } else { 345. }) * f.scale;
        let max_speed = (2. * accel * dist).sqrt().min(cruise * f.scale);
        let desired = offset.unit().mul(max_speed);
        let delta = desired.minus(self.velocity);
        self.velocity = self
            .velocity
            .plus(delta.unit().mul(delta.norm().min(accel * dt)));
        let mut v = self.velocity;
        if desired.x * m.facing < -2. && v.x * desired.x > 0. {
            if m.walk > 0. {
                self.velocity = Point::default();
                v = self.velocity;
            } else {
                m.facing = desired.x.signum();
            }
        }
        let from = self.pos;
        self.pos = f.clamp(if dist <= v.norm() * dt + 0.4 && dist < 6. * f.scale {
            goal
        } else {
            from.plus(v.mul(dt))
        });
        let shift = self.pos.minus(from).mul(1. / f.scale);
        let actual = shift.mul(1. / dt.max(0.0001));
        m.drive(dt, actual.x, actual.y, shift.norm());
        if self.pos.distance(goal) < 1.25 * f.scale {
            self.velocity = Point::default();
            true
        } else {
            false
        }
    }
    fn explore(&mut self, f: Field) {
        let mut dest = self.pos;
        for _ in 0..6 {
            // Prefer changing direction and height; avoid repeated wall bounces.
            let x = mix(f.left, f.right, self.random());
            let y = mix(f.top, f.bottom, 0.13 + 0.87 * self.random());
            let off = Point::new(x - self.pos.x, y - self.pos.y);
            let len = off.norm().min((260. + self.random() * 365.) * f.scale);
            let step = off.unit().mul(len);
            dest = f.clamp(self.pos.plus(Point::new(
                step.x,
                step.y.clamp(-225. * f.scale, 225. * f.scale),
            )));
            if (dest.x - self.pos.x).abs() > 140. * f.scale {
                break;
            }
        }
        self.mode = Mode::Walk(dest);
        self.roams += 1;
    }
    pub fn step(
        &mut self,
        dt: f64,
        f: Field,
        cursor: Option<Point>,
        edges: &[Ledge],
        m: &mut Motion,
        input: Input,
    ) {
        let dt = dt.min(0.07);
        // Anchor the limit to the last deliberate placement, never to a
        // previous autonomous step. Work mode has no pointer or ledges.
        let quiet = input.home.is_some();
        let mut input = input;
        let (f, cursor, edges) = if let Some(home) = input.home {
            input.follow = false;
            input.request = false;
            let p = f.clamp(home);
            let zone = Field {
                left: (p.x - 24.).max(f.left),
                right: (p.x + 24.).min(f.right),
                top: p.y,
                bottom: p.y,
                scale: f.scale,
            };
            if !matches!(self.mode, Mode::Idle(_) | Mode::Inspect(_) | Mode::Walk(_)) {
                self.reset(self.pos);
            }
            (zone, None, &edges[..0])
        } else {
            (f, cursor, edges)
        };
        self.pos = f.clamp(self.pos);
        let cursor = cursor.filter(|p| f.contains(*p));
        let travel = cursor
            .zip(self.cursor)
            .map_or(0., |(p, q)| p.distance(q) / f.scale);
        self.still += dt;
        if let Some((now, last)) = cursor.zip(self.cursor) {
            let velocity = now.minus(last).mul(1. / dt.max(0.005));
            self.mouse_speed = self
                .mouse_speed
                .plus(velocity.minus(self.mouse_speed).mul(1. - (-15. * dt).exp()));
            if now.distance(last) >= 2.0 {
                self.still = 0.;
            }
        }
        self.cursor = cursor;
        self.edge_delay -= dt;
        self.chase_delay -= dt;
        self.pounce_delay -= dt;
        let low = m.stalk;
        self.quiet -= dt;
        m.grounded();
        let mut perch = 0.;
        let mut nose = 0.;
        let mut drove = false;
        let start = self.pos;
        if input.blocked {
            self.reset(self.pos);
        } else if input.request {
            self.curl_up(edges, f, true);
        } else if !input.enabled {
            if !self.seated() && !matches!(self.mode, Mode::Jump(_) | Mode::Pounce(_)) {
                self.mode = Mode::Idle(3.);
            }
        }
        let distance = cursor.map_or(f64::INFINITY, |p| {
            p.distance(self.pos.plus(Point::new(0., -90. * f.scale))) / f.scale
        });
        let social = input
            .needs
            .filter(|_| input.enabled && !input.follow && !input.blocked && !input.request);
        let mut stay = false;
        if let Some(needs) = social {
            let scene = Scene {
                idle: matches!(self.mode, Mode::Idle(_)) && m.walk < 0.15,
                seated: self.seated(),
                hovered: input.hovered,
                pointer: cursor.map(|p| {
                    (
                        (p.x - self.pos.x) / f.scale,
                        (p.y - self.pos.y) / f.scale + 104.,
                    )
                }),
                travel,
                speed: self.mouse_speed.norm() / f.scale,
                still: self.still,
            };
            match self.instinct.decide(dt, needs, scene) {
                Plan::Go(route) if !quiet => self.route(route, f, m.facing),
                Plan::Go(_) => self.instinct.cancel(),
                Plan::Stay if scene.idle => stay = true,
                _ => (),
            }
            let greeting = matches!(self.mode, Mode::Route(Route::Greet | Route::Food, _));
            if scene.idle || scene.seated || greeting {
                m.cat.ease(self.instinct.pose(greeting), dt);
            } else {
                m.cat.ease(Default::default(), dt);
            }
        } else {
            // Manual replay shares the exact same pose as spontaneous grooming.
            let pose = match m.gesture {
                Some((crate::motion::Gesture::Scratch(right), q)) => {
                    crate::instinct::Language::scratching(
                        q * crate::scratch::DURATION,
                        if right { 1. } else { -1. },
                    )
                }
                _ => Default::default(),
            };
            m.cat.ease(pose, dt);
        }
        let interested = input.enabled
            && !stay
            && social.map_or(true, |n| self.instinct.can_chase(n))
            && !input.blocked
            && !input.hovered
            && self.quiet <= 0.
            && (input.follow || self.still < 0.16 && distance < 520. && self.chase_delay <= 0.);
        let can_chase = matches!(self.mode, Mode::Idle(_) | Mode::Walk(_) | Mode::Inspect(_));
        if can_chase
            && interested
            && distance > 144.
            && cursor.is_some_and(|p| self.pos.distance(self.target(p, f)) > 14. * f.scale)
        {
            self.mode = Mode::Stalk(0.);
        }
        if !input.blocked {
            match self.mode {
                Mode::Idle(time) => {
                    if input.enabled && !input.hovered && !input.follow && !stay {
                        if time > dt {
                            self.mode = Mode::Idle(time - dt)
                        } else if self.edge_delay <= 0. && !edges.is_empty() {
                            self.curl_up(edges, f, false)
                        } else {
                            if quiet {
                                let x = if self.pos.x < (f.left + f.right) * 0.5 {
                                    f.right
                                } else {
                                    f.left
                                };
                                self.mode = Mode::Walk(Point::new(
                                    mix(self.pos.x, x, 0.78 + 0.22 * self.random()),
                                    f.bottom,
                                ));
                            } else {
                                self.explore(f)
                            }
                        }
                    }
                }
                Mode::Route(route, goal) => {
                    let visiting = matches!(route, Route::Greet | Route::Food);
                    if visiting
                        && (cursor.is_none()
                            || self.still < 0.1 && self.mouse_speed.norm() > 210. * f.scale)
                    {
                        self.mode = Mode::Idle(0.55);
                    } else if input.hovered && route != Route::Leave {
                        self.mode = Mode::Idle(1.8);
                        if visiting {
                            self.instinct.arrived(route);
                        }
                    } else {
                        drove = true;
                        let speed = match route {
                            Route::Leave => 128.,
                            Route::Greet | Route::Food => 99.,
                            _ => 352.,
                        };
                        if self.approach(goal, speed, dt, f, m) {
                            if route == Route::Zoom {
                                self.route(Route::Return, f, m.facing);
                            } else {
                                self.mode = Mode::Idle(2.8);
                                self.instinct.arrived(route);
                                self.quiet = 1.;
                            }
                        }
                    }
                }
                Mode::Walk(goal) => {
                    if input.hovered {
                        self.mode = Mode::Idle(1.5)
                    } else {
                        drove = true;
                        let speed = if quiet {
                            50.
                        } else {
                            86. + (self.roams % 4) as f64 * 11.
                        };
                        if self.approach(goal, speed, dt, f, m) {
                            self.mode = Mode::Inspect(1.45)
                        }
                    }
                }
                Mode::Inspect(time) => {
                    nose = beat(time, 0., 0.26, 1.1, 1.45) * (0.8 + 0.2 * (time * 13.).sin());
                    if time <= dt {
                        let pause = if quiet {
                            14. + self.random() * 18.
                        } else {
                            1.8 + self.random() * 3.1
                        };
                        self.mode = Mode::Idle(pause);
                    } else {
                        self.mode = Mode::Inspect(time - dt)
                    }
                }
                Mode::Stalk(time) => {
                    if input.hovered || cursor.is_none() {
                        self.mode = Mode::Idle(1.5)
                    } else if let Some(p) = cursor {
                        if ready_to_launch(m, p.x - self.pos.x) {
                            let t = time + dt;
                            let creeping =
                                distance < 370. && self.mouse_speed.norm() < 155. * f.scale;
                            let delay = if creeping { 0.78 } else { 0.31 };
                            m.stalk = smooth(t / 0.25);
                            self.mode = Mode::Stalk(t);
                            if t >= delay {
                                if !self.spring(p, f, m.facing) {
                                    self.mode = Mode::Chase
                                }
                            } else if t > 0.27 && distance > 184. && creeping {
                                drove = true;
                                self.approach(self.target(p, f), 51., dt, f, m);
                            }
                        } else {
                            // Stay low while stepping around to face the prey.
                            m.stalk = low;
                        }
                    }
                }
                Mode::Pounce(j) => {
                    self.pounce(j, dt, f, m);
                    if social.is_some() && matches!(self.mode, Mode::Idle(_)) {
                        self.instinct.cue(Cue::Caught, m.t);
                    }
                }
                Mode::Chase => {
                    if input.hovered
                        || cursor.is_none()
                        || distance < 117.
                        || (!input.follow && self.still > 1.85)
                    {
                        self.mode = Mode::Idle(2.2);
                        self.chase_delay = 1.5;
                        self.velocity = Point::default();
                    } else if let Some(p) = cursor {
                        // Finish the crossover before lifting the chest to run.
                        m.stalk = low * (-7. * dt * (1. - m.pivot)).exp();
                        if !self.spring(p, f, m.facing) {
                            let goal = self.target(p, f);
                            drove = true;
                            if self.approach(goal, 365., dt, f, m) {
                                self.mode = Mode::Idle(2.25);
                                self.chase_delay = 1.2;
                                if social.is_some() && self.random() < 0.42 {
                                    self.instinct.cue(Cue::Caught, m.t)
                                }
                            }
                        }
                    }
                }
                Mode::Approach(seat) => {
                    if let Some(p) = seat.locate(edges, self.pos) {
                        let x = p.x - self.pos.x;
                        if x.abs() > 245. * f.scale {
                            drove = true;
                            self.approach(
                                Point::new(p.x - x.signum() * 190. * f.scale, self.pos.y),
                                143.,
                                dt,
                                f,
                                m,
                            );
                        } else {
                            self.jump(p, Some(seat), f)
                        }
                    } else {
                        self.mode = Mode::Idle(1.5)
                    }
                }
                Mode::Jump(mut j) => {
                    if j.elapsed >= 0. || ready_to_launch(m, j.end.x - j.start.x) {
                        j.elapsed += dt;
                    } else {
                        j.elapsed = -0.32;
                    }
                    if let Some(seat) = j.seat {
                        if let Some(end) = seat.locate(edges, j.end) {
                            if end.distance(j.end) > 5. && j.elapsed < 0. {
                                let mut next = Jump::new(j.start, end, j.seat, f);
                                next.elapsed = j.elapsed;
                                j = next;
                            } else if j.elapsed >= 0. {
                                // Follow a gently moving landing spot. Abandon a
                                // vanishing or rapidly relocated target safely.
                                if end.distance(j.end.plus(j.correction)) > 125. * f.scale {
                                    j.seat = None
                                } else {
                                    let error = end.minus(j.end.plus(j.correction));
                                    let limit = 240. * dt * f.scale;
                                    let correction =
                                        error.mul((limit / error.norm().max(0.01)).min(1.));
                                    j.correction = j.correction.plus(correction);
                                }
                            }
                        } else {
                            j.seat = None
                        }
                    }
                    if j.elapsed < 0. {
                        m.crouch = beat(j.elapsed, -0.32, -0.1, -0.05, 0.);
                        m.stalk = smooth((j.elapsed + 0.32) / 0.18);
                        self.mode = Mode::Jump(j)
                    } else {
                        self.pos = f.clamp(j.at(j.elapsed));
                        let q = (j.elapsed / j.duration).min(1.);
                        m.stalk = 1. - smooth(q * 5.);
                        m.in_flight(q, j.ascent / j.duration);
                        m.crouch = smooth((q - 0.86) / 0.14) * 0.18;
                        if q >= 1. {
                            m.land();
                            if let Some(seat) = j.seat.filter(|s| {
                                s.locate(edges, self.pos)
                                    .is_some_and(|p| p.distance(self.pos) < 42. * f.scale)
                            }) {
                                let other = edges.iter().any(|e| {
                                    e.window != seat.id && Some(e.window) != self.last_window
                                });
                                let pause = if other && self.transfers < 2 {
                                    4. + self.random() * 3.
                                } else {
                                    10. + self.random() * 9.
                                };
                                self.mode = Mode::Lounge(seat, pause);
                            } else if self.pos.y < f.bottom - 18. * f.scale {
                                self.ground(f)
                            } else {
                                self.mode = Mode::Idle(3.6)
                            }
                        } else {
                            self.mode = Mode::Jump(j)
                        }
                    }
                }
                Mode::Lounge(seat, time) => {
                    if let Some(p) = seat.locate(edges, self.pos) {
                        if input.follow {
                            self.ground(f)
                        } else if time <= 0. && input.enabled && !input.hovered {
                            if !self.transfer(seat, edges, f, false) {
                                self.ground(f)
                            }
                        } else {
                            self.pos = self.pos.plus(p.minus(self.pos).mul(1. - (-32. * dt).exp()));
                            // Let the rear paws settle before folding into the sill pose.
                            perch = 1. - smooth((m.walk - 0.05) / 0.35);
                            self.mode =
                                Mode::Lounge(seat, if input.enabled { time - dt } else { time });
                        }
                    } else {
                        self.ground(f)
                    }
                }
            }
        }
        if !drove {
            self.velocity = Point::default();
            // During the little step back from the pointer the body moves
            // backwards, but the planted paws are still on the same floor.
            let recoil = if self.pouncing() && m.flight.is_none() {
                self.pos.minus(start).mul(1. / f.scale)
            } else {
                Point::default()
            };
            m.drive(dt, 0., 0., 0.);
            if let Some(pads) = &mut m.pads {
                for pad in pads.iter_mut().filter(|p| p.free == 0.) {
                    pad.x -= recoil.x;
                    pad.y -= recoil.y;
                }
            }
        }
        m.perch = mix(
            perch,
            m.perch,
            (-dt * if perch > 0. { 4.8 } else { 13. }).exp(),
        );
        m.sniff = mix(nose, m.sniff, (-dt * 10.).exp());
    }
}
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub home: Option<Point>,
    pub enabled: bool,
    pub follow: bool,
    pub hovered: bool,
    pub blocked: bool,
    pub request: bool,
    pub needs: Option<Needs>,
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: Field = Field {
        left: 124.,
        right: 1156.,
        top: 230.,
        bottom: 882.,
        scale: 1.,
    };
    const EDGE: Ledge = Ledge {
        window: 7,
        lo: 540.,
        hi: 700.,
        y: 356.,
        lower: false,
    };
    const DT: f64 = 1. / 60.;
    fn advance(b: &mut Brain, m: &mut Motion, input: Input, edges: &[Ledge], mouse: Option<Point>) {
        m.step(DT, false, false, None);
        b.step(DT, F, mouse, edges, m, input);
        assert_eq!(b.pos, F.clamp(b.pos));
        assert!(b.pos.x.is_finite() && b.pos.y.is_finite());
    }
    #[test]
    fn social_visit_leaves_space_and_ends_with_a_cheek_rub() {
        let mut b = Brain::new(Point::new(850., 700.), 301);
        let mut m = Motion::default();
        let n = Needs::new(&crate::pet::Pet::new(0, 1), 13);
        let mut seen = [false; 4];
        for _ in 0..60 * 12 {
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    needs: Some(n),
                    ..Default::default()
                },
                &[],
                Some(Point::new(580., 595.)),
            );
            seen[0] |= matches!(b.mode, Mode::Route(Route::Greet, _)) && m.cat.upright > 0.9;
            seen[1] |= m.cat.sniff > 0.6;
            seen[2] |= m.cat.bunt < -0.6;
            seen[3] |= b.instinct.activity() == Activity::Blink;
            assert!(b.pos.x >= 689.);
        }
        assert_eq!(seen, [true; 4]);
    }
    #[test]
    fn petting_limits_lead_to_retreat_not_another_chase() {
        let mut b = Brain::new(Point::new(560., 600.), 45);
        let mut m = Motion::default();
        let n = Needs::new(&crate::pet::Pet::new(0, 1), 13);
        for i in 0..4 {
            b.instinct.cue(Cue::Pet(-20., false), i as f64 * 0.5);
        }
        let mut warned = false;
        for i in 0..300 {
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    needs: Some(n),
                    hovered: i < 80,
                    ..Default::default()
                },
                &[],
                Some(Point::new(540., 502.)),
            );
            warned |= m.cat.warn > 0.85;
            assert!(!matches!(b.mode, Mode::Chase | Mode::Pounce(_)));
        }
        assert!(warned && b.pos.x > 699.);
    }
    #[test]
    fn quiet_hours_can_run_without_manual_commands() {
        let mut b = Brain::new(Point::new(712., 700.), 7894);
        let mut m = Motion::default();
        let n = Needs::new(&crate::pet::Pet::new(0, 1), 14);
        let mut slept = false;
        let mut woke = false;
        for _ in 0..60 * 130 {
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    needs: Some(n),
                    ..Default::default()
                },
                &[],
                None,
            );
            slept |= m.cat.nap > 0.9;
            woke |= slept && m.cat.stretch > 0.9;
        }
        assert!(slept && woke);
    }
    #[test]
    fn about_turn_leads_with_the_eyes_and_finishes_with_the_tail() {
        for hz in [30, 60, 144] {
            let dt = 1. / hz as f64;
            for speed in [51., 103., 365.] {
                for side in [-1., 1.] {
                    let mut m = Motion::default();
                    let mut b = Brain::new(Point::new(640., 600.), 27);
                    m.stalk = if speed < 60. { 1. } else { 0. };
                    let mut crossed = [None; 5];
                    for i in -hz..hz {
                        let dir = if i < 0 { -side } else { side };
                        let goal = Point::new(640. + 510. * dir, 600.);
                        m.step(dt, false, false, Some((dir, 0.)));
                        b.approach(goal, speed, dt, F, &mut m);
                        if i < 0 {
                            continue;
                        }
                        assert!(
                            m.standing() > 0.94,
                            "sat down at {hz} Hz, {speed}, frame {i}"
                        );
                        let h = m.heading;
                        let chain = [h.eyes, h.head, h.shoulders, h.hips, -m.tail_side];
                        for (when, x) in crossed.iter_mut().zip(chain) {
                            if x * side > 0. && when.is_none() {
                                *when = Some(i);
                            }
                        }
                    }
                    let times = crossed.map(|i| i.expect("unfinished turn"));
                    assert!(
                        times.windows(2).all(|w| w[0] < w[1]),
                        "{hz} Hz, {speed}, {side}: {times:?}"
                    );
                    assert!(times[1] as f64 * dt < 0.15);
                }
            }
        }
    }
    #[test]
    fn stalking_does_not_straighten_when_the_pointer_crosses() {
        let mut b = Brain::new(Point::new(640., 600.), 27);
        let mut m = Motion::default();
        b.mode = Mode::Stalk(0.);
        let automatic = Input {
            enabled: true,
            ..Input::default()
        };
        for _ in 0..26 {
            advance(&mut b, &mut m, automatic, &[], Some(Point::new(345., 510.)));
        }
        assert_eq!(m.stalk, 1.);
        for _ in 0..20 {
            advance(&mut b, &mut m, automatic, &[], Some(Point::new(910., 510.)));
            assert!(
                m.heading.low > 0.97 && m.standing() > 0.94,
                "t={} low={} stand={} mode={:?}",
                m.t,
                m.heading.low,
                m.standing(),
                b.mode
            );
        }
        assert!(m.facing > 0. && m.heading.head > 0.75);
    }
    #[test]
    fn stalk_brake_then_reverse() {
        let mut m = Motion::default();
        let mut b = Brain::new(Point::new(700., 600.), 27);
        let automatic = Input {
            enabled: true,
            ..Input::default()
        };
        let mut ran = false;
        for i in 0..170 {
            let mouse = Point::new((660. - 3. * i as f64).max(180.), 501.);
            advance(&mut b, &mut m, automatic, &[], Some(mouse));
            ran |= m.run > 0.4;
        }
        assert!(ran);
        assert!(b.pos.x > 280. && b.pos.x < 400.);
        let target = Point::new(1100., 520.);
        for _ in 0..260 {
            advance(
                &mut b,
                &mut m,
                Input {
                    follow: true,
                    ..automatic
                },
                &[],
                Some(target),
            )
        }
        assert!(b.pos.x > 930. && b.pos.x < 1000.);
        let frozen = b.pos;
        for _ in 0..100 {
            advance(
                &mut b,
                &mut m,
                Input {
                    blocked: true,
                    ..automatic
                },
                &[],
                Some(target),
            )
        }
        assert_eq!(b.pos, frozen)
    }
    #[test]
    fn window_moves_and_closes() {
        let mut m = Motion::default();
        m.walk = 1.;
        m.facing = 1.;
        let mut b = Brain::new(Point::new(765., 820.), 13);
        let automatic = Input {
            enabled: true,
            ..Input::default()
        };
        let mut saw_flight = false;
        for frame in 0..190 {
            advance(
                &mut b,
                &mut m,
                Input {
                    request: frame == 0,
                    ..automatic
                },
                &[EDGE],
                None,
            );
            if m.air > 0.1 {
                assert!(m.facing < 0.);
                saw_flight = true;
            }
        }
        assert!(saw_flight && m.perch > 0.98);
        assert_eq!(b.pos.y, EDGE.y);
        let x = b.pos.x;
        let moved = Ledge {
            lo: EDGE.lo - 156.,
            hi: EDGE.hi - 156.,
            y: 440.,
            ..EDGE
        };
        for _ in 0..45 {
            advance(&mut b, &mut m, automatic, &[moved], None)
        }
        assert!((b.pos.x - x + 156.).abs() < 0.01);
        assert!((b.pos.y - 440.).abs() < 0.01);
        for _ in 0..145 {
            advance(&mut b, &mut m, automatic, &[], None)
        }
        assert_eq!(b.pos.y, F.bottom);
        assert!(m.perch < 0.01)
    }
    #[test]
    fn explores_two_dimensions_and_finds_a_ledge_unprompted() {
        let mut m = Motion::default();
        let mut b = Brain::new(Point::new(525., 715.), 93);
        let start = b.pos;
        let mut explored = (false, false, false);
        let mut decisions = 0;
        for _ in 0..60 * 80 {
            // Simulate a desktop with no window list outside of the
            // decision window or an ongoing approach, jump or perch.
            let edges: &[Ledge] = if b.choosing_ledge() || b.watching() {
                decisions += b.choosing_ledge() as usize;
                &[EDGE]
            } else {
                &[]
            };
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    ..Input::default()
                },
                edges,
                None,
            );
            if matches!(b.mode, Mode::Walk(_)) {
                explored.0 |= (b.pos.x - start.x).abs() > 90.;
                explored.1 |= (b.pos.y - start.y).abs() > 55.;
            }
            explored.2 |= m.perch > 0.95
        }
        assert_eq!(explored, (true, true, true));
        assert!((1..30).contains(&decisions));
    }
    #[test]
    fn stalk_spring_and_release_the_pointer() {
        let mut m = Motion::default();
        let mut b = Brain::new(Point::new(630., 650.), 31);
        let input = Input {
            enabled: true,
            ..Input::default()
        };
        let mut seen = [false; 4];
        let mut last = b.pos;
        let mut landings = 0;
        let mut airborne = false;
        for i in 0..300 {
            let mouse = Point::new(455. - ((i as f64 - 55.).clamp(0., 32.)) * 2., 595.);
            advance(&mut b, &mut m, input, &[], Some(mouse));
            seen[0] |= m.stalk > 0.9 && b.pos.x < 625.;
            seen[1] |= m.wiggle.abs() > 0.6;
            seen[2] |= b.pouncing() && m.air > 0.8 && m.pounce > 0.8;
            seen[3] |= b.pouncing() && m.pounce > 0.8 && b.pos.y > 600.;
            if b.pouncing() && !airborne {
                landings += 1
            }
            airborne = b.pouncing();
            assert!(last.distance(b.pos) < 22.);
            last = b.pos;
        }
        assert_eq!(seen, [true; 4]);
        assert_eq!(landings, 1);
        assert!(b.pos.x > 507. && !b.pouncing());
    }
    #[test]
    fn transfers_between_distinct_windows_without_touching_ground() {
        let mut m = Motion::default();
        let mut b = Brain::new(Point::new(650., 800.), 5);
        let edges = [
            EDGE,
            Ledge {
                window: 8,
                lo: 157.,
                hi: 305.,
                y: 521.,
                lower: false,
            },
        ];
        let mut visited = Vec::new();
        let mut highest = F.bottom;
        for i in 0..60 * 13 {
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    request: i == 0,
                    ..Input::default()
                },
                &edges,
                None,
            );
            if !visited.is_empty() {
                assert!(b.pos.y < 540.);
                highest = highest.min(b.pos.y);
            }
            if let Mode::Lounge(s, _) = b.mode {
                if visited.last() != Some(&s.id) {
                    visited.push(s.id);
                }
            }
        }
        assert_eq!(visited, [7, 8]);
        assert!(highest < EDGE.y - 24.);
        // Explicit E allows a return trip. It must not change seats within the same window.
        advance(
            &mut b,
            &mut m,
            Input {
                request: true,
                enabled: true,
                ..Input::default()
            },
            &edges,
            None,
        );
        assert!(matches!(
            b.mode,
            Mode::Jump(Jump {
                seat: Some(Seat { id: 7, .. }),
                ..
            })
        ));
    }
    #[test]
    fn losing_a_landing_spot_does_not_teleport_the_cat() {
        let mut m = Motion::default();
        let mut b = Brain::new(Point::new(670., EDGE.y), 4);
        let seat = Seat {
            id: EDGE.window,
            u: 0.5,
            lower: false,
        };
        let target = Ledge {
            window: 29,
            lo: 200.,
            hi: 330.,
            y: 492.,
            lower: false,
        };
        assert!(b.transfer(seat, &[EDGE, target], F, false));
        let mut last = b.pos;
        for i in 0..240 {
            let edges = [EDGE, target];
            advance(
                &mut b,
                &mut m,
                Input {
                    enabled: true,
                    ..Input::default()
                },
                if i < 34 { &edges } else { &[EDGE] },
                None,
            );
            assert!(last.distance(b.pos) < 32.);
            last = b.pos;
        }
        assert_eq!(b.pos.y, F.bottom);
    }
    #[test]
    fn jump_has_no_surface_teleport() {
        for y in [230., 305., 742., 882.] {
            let j = Jump::new(Point::new(420., 730.), Point::new(640., y), None, F);
            assert!(j.at(0.).distance(j.start) < 1e-6);
            assert!(j.at(j.duration).distance(j.end) < 1e-6);
            assert!(j.at(j.ascent).y >= F.top - 1e-6)
        }
    }
    #[test]
    fn quiet_mode_never_drifts_or_chases() {
        for x in [F.left, 630., F.right] {
            let home = Point::new(x, 410.);
            let mut b = Brain::new(home, 99);
            let mut m = Motion::default();
            let mut moved = false;
            for frame in 0..9000 {
                let dt = 1. / 60.;
                m.step(dt, false, false, None);
                b.step(
                    dt,
                    F,
                    Some(Point::new(150. + (frame % 1000) as f64, 300.)),
                    &[],
                    &mut m,
                    Input {
                        home: Some(home),
                        enabled: true,
                        follow: true,
                        request: true,
                        ..Default::default()
                    },
                );
                assert!(b.pos.distance(home) <= 24.0001 && b.pos.y == home.y);
                assert!(!b.watching() && !b.pouncing() && b.cursor.is_none());
                moved |= b.pos.distance(home) > 10.;
            }
            assert!(moved);
        }
    }
    #[test]
    fn changing_direction_releases_before_replanting() {
        for dt in [1. / 30., 1. / 60., 0.052] {
            let mut b = Brain::new(Point::new(680., 650.), 40);
            let mut m = Motion::default();
            let input = Input {
                enabled: true,
                follow: true,
                ..Default::default()
            };
            let mut turns = 0;
            for i in 0..(36. / dt) as usize {
                let t = i as f64 * dt;
                let before = b.pos;
                let previous = m.pads;
                let heading = m.facing;
                let w = m.walk;
                let cursor = Point::new(
                    630. + 529. * (t * 1.73).cos(),
                    481. + 342. * (t * 2.7).sin(),
                );
                m.step(dt, false, false, None);
                b.step(dt, F, Some(cursor), &[], &mut m, input);
                if heading != m.facing {
                    assert!(w < 0.025);
                    turns += 1;
                }
                if let Some(pads) = m.pads {
                    for (j, pad) in pads.into_iter().enumerate() {
                        assert!(
                            pad.x.abs() < 108. && pad.y < 6.,
                            "t={t}, dt={dt} pad {j} {pad:?}"
                        );
                        if let Some(old) = previous.map(|p| p[j]) {
                            if old.free == 0. && pad.free == 0. {
                                let a = before.plus(Point::new(old.x, old.y));
                                let z = b.pos.plus(Point::new(pad.x, pad.y));
                                assert!(a.distance(z) < 1e-6, "pad {j} slip at {t}");
                            }
                        }
                    }
                }
            }
            assert!(turns > 5);
        }
    }
}
