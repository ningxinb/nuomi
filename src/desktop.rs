//! Shared input, animation, state and task handling. The platform front ends
//! only enqueue events and submit complete frames on the UI thread.
#[cfg_attr(windows, path = "desktop/win32.rs")]
#[cfg_attr(unix, path = "desktop/linux.rs")]
pub(crate) mod platform;
mod work;
use crate::{
    app::*,
    behavior::{self, Brain, Field, Ledge, Point},
    draw::{Canvas, Ptr},
    instinct::{Cue, Needs},
    notebook::{self, Notebook, Preferences},
    pet::{self, Pet},
    settings, ui,
    windows::Scanner,
};
pub use platform::run;
use platform::{area, calendar, live_activity, lock_file};
use std::{
    cell::{Cell, RefCell},
    fs::{File, OpenOptions},
    io::{self, Seek, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
impl Area {
    fn field(self, z: f64) -> Field {
        let x = self.x as f64;
        let y = self.y as f64;
        let left = x + 124. * z;
        let top = y + 230. * z;
        Field {
            left,
            top,
            right: (x + self.w as f64 - 124. * z).max(left),
            bottom: (y + self.h as f64 - 18. * z).max(top),
            scale: z,
        }
    }
    fn contain(self, (x, y): (i32, i32), (w, h): (i32, i32)) -> (i32, i32) {
        (
            x.clamp(self.x, (self.x + self.w - w).max(self.x)),
            y.clamp(self.y, (self.y + self.h - h).max(self.y)),
        )
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
enum Input {
    Pointer {
        kind: u8,
        button: u32,
        local: (f64, f64),
        root: (i32, i32),
    },
    Leave,
    Blur,
    Key(u32, bool, bool),
    OpenTasks,
    OpenSettings,
    Tool(usize),
    #[cfg(windows)]
    Close,
}
struct Press {
    root: (i32, i32),
    win: (i32, i32),
    action: Option<Action>,
    last_x: i32,
}
struct Desktop {
    win: Ptr,
    app: App,
    canvas: Canvas,
    #[cfg(unix)]
    spans: Vec<Area>,
    #[cfg(unix)]
    custom_input: bool,
    #[cfg(windows)]
    bitmap: platform::Bitmap,
    tasks: Option<Notebook>,
    settings: Option<Preferences>,
    tools: work::Work,
    press: Option<Press>,
    pos: (i32, i32),
    path: PathBuf,
    frame: FrameClock,
    trace_frame: Option<Cell<Option<i64>>>,
    work: Area,
    brain: Brain,
    scanner: Scanner,
    ledges: Vec<Ledge>,
    scan_at: f64,
    monitor_at: f64,
    layer_at: f64,
    hour: u8,
    lock: File,
    last_activity: &'static str,
    save_failed: bool,
    day: u64,
}
thread_local! {
    static EVENTS:RefCell<Vec<Input>>=const{RefCell::new(Vec::new())};
}
fn enqueue(e: Input) {
    EVENTS.with(|q| {
        let mut events = q.borrow_mut();
        // Only the last pointer position in a burst is visible. Preserve
        // ordering across button, leave and keyboard events.
        if matches!(e, Input::Pointer { kind: 0, .. }) {
            if let Some(last @ Input::Pointer { kind: 0, .. }) = events.last_mut() {
                *last = e;
                return;
            }
        }
        events.push(e);
    })
}
// Advance exactly once for each display tick. The clock timestamp is
// stable across GTK's update/paint phases, including on a busy desktop.
#[derive(Default)]
struct FrameClock(Option<i64>);
impl FrameClock {
    fn delta(&mut self, micros: i64) -> f64 {
        let elapsed = self
            .0
            .replace(micros)
            .map_or(0, |last| micros.saturating_sub(last));
        // A suspended display must not cause a giant physics step on resume.
        elapsed.clamp(0, 250_000) as f64 / 1_000_000.
    }
}

impl Desktop {
    fn open(win: Ptr) -> io::Result<Self> {
        let path = pet::save_path();
        let lock = lock_file(&path)?;
        let now = now();
        let (day, hour) = calendar();
        let p = match Pet::load(&path, now, day) {
            Ok(p) => p,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Pet::new(now, day),
            Err(e) => return Err(e),
        };
        let mut app = App::new(p, now);
        app.calendar(now, day);
        let (w, h) = app.dimensions();
        let work = area(app.pet.pos.map(|(x, y)| (x, y - 1)));
        let (x, y) = app
            .pet
            .pos
            .unwrap_or((work.x + work.w - w / 2 - 40, work.y + work.h - 36));
        let pos = work.contain((x - w / 2, y - h), (w, h));
        let mut tools = work::Work::default();
        if app.pet.hotkeys {
            tools.pages.conflicts = platform::tools::hotkeys(win, true);
        }
        Ok(Self {
            tools,
            win,
            app,
            canvas: Canvas::desktop(w, h),
            #[cfg(windows)]
            bitmap: platform::Bitmap::new()?,
            #[cfg(unix)]
            spans: Vec::with_capacity(512),
            #[cfg(unix)]
            custom_input: false,
            tasks: None,
            settings: None,
            press: None,
            pos,
            path,
            frame: FrameClock::default(),
            trace_frame: std::env::var_os("NUOMI_TRACE_FRAMES").map(|_| Cell::new(None)),
            work,
            brain: Brain::new(Point::default(), now),
            ledges: vec![],
            scanner: Scanner::new(),
            scan_at: 0.,
            monitor_at: 0.,
            layer_at: 0.,
            hour,
            lock,
            last_activity: "",
            save_failed: false,
            day,
        })
    }

    fn save(&mut self) {
        self.app.dirty = false;
        if let Err(e) = self.app.pet.save(&self.path) {
            if !self.save_failed {
                eprintln!("无法保存进度：{e}");
            }
            self.save_failed = true;
        } else {
            self.save_failed = false
        }
    }
    fn move_to(&mut self, pt: (i32, i32)) {
        self.pos = self.work.contain(pt, self.app.dimensions());
        platform::move_window(self.win, self.pos)
    }
    fn remember(&mut self) {
        let (w, h) = self.app.dimensions();
        self.app.pet.pos = Some((self.pos.0 + w / 2, self.pos.1 + h));
        self.app.dirty = true;
        self.brain.reset(self.feet());
        self.scan_at = 0.;
    }
    fn sync_size(&mut self) {
        let (w, h) = self.canvas.size();
        let (nw, nh) = self.app.dimensions();
        if (w, h) == (nw, nh) {
            return;
        }
        let anchor = (self.pos.0 + w / 2, self.pos.1 + h);
        self.canvas = Canvas::desktop(nw, nh);
        self.press = None;
        self.app.drag = false;
        self.app.mouse = (-1., -1.);
        self.work = area(Some((anchor.0, anchor.1 - 1)));
        platform::resize(self.win, nw, nh);
        self.move_to((anchor.0 - nw / 2, anchor.1 - nh));
        self.remember();
    }
    fn action(&mut self, action: Action) {
        if matches!(action, Action::Trick(crate::motion::Gesture::Scratch(_)))
            && (self.brain.watching() || self.brain.pouncing())
        {
            return;
        }
        if self.app.pet.quiet && matches!(action, Action::Follow | Action::Perch) {
            self.hint("已禁止跟随，按 Q 恢复自由活动");
            return;
        }
        let previous = self.app.pet.daily[0];
        self.app.hit(action);
        if action == Action::Quiet {
            self.remember();
            self.ledges.clear();
            if !self.app.panel_open {
                self.hint(if self.app.pet.quiet {
                    "禁止跟随已开启 · 左右各 24 像素"
                } else {
                    "禁止跟随已关闭"
                });
            }
        }
        let routine = &mut self.brain.instinct;
        if self.app.pet.daily[0] != previous
            && self.app.pet.walk
            && !self.app.follow
            && self.app.pet.focus.is_none()
        {
            match action {
                Action::Care(pet::Care::Pet) => {
                    let (x, y) = self.app.mouse;
                    routine.cue(
                        Cue::Pet(x - 124., x > 191. && y > 154. && self.app.motion.walk < 0.1),
                        self.app.motion.t,
                    );
                }
                Action::Care(pet::Care::Feed) => routine.cue(Cue::Fed, self.app.motion.t),
                Action::Care(pet::Care::Play) => routine.cue(Cue::Played, self.app.motion.t),
                _ => routine.cancel(),
            }
        } else if !matches!(
            action,
            Action::Tasks | Action::Top | Action::Wear(_) | Action::Care(pet::Care::Pet)
        ) {
            routine.cancel();
        }
        if self.app.pet.sleeping {
            routine.cancel()
        }
        if action == Action::Tasks {
            if self.app.panel_open {
                if self.tasks.is_none() {
                    self.tasks =
                        unsafe { Notebook::new(self.win, self.path.with_file_name("todos.txt")) };
                }
                let (x, y) = self.panel_position(notebook::WIDTH, notebook::HEIGHT);
                let Some(panel) = self.tasks.as_mut() else {
                    self.app.panel_open = false;
                    return;
                };
                panel.open(x, y, self.app.pet.look);
            } else if self.settings.take().is_some() {
                self.app.motion.look = self.app.pet.look;
                self.keep_above(true);
            } else if let Some(panel) = &mut self.tasks {
                panel.hide();
                self.scan_at = 0.;
                self.keep_above(true);
            }
        }
        if matches!(
            action,
            Action::Roam | Action::Follow | Action::Stop | Action::Start(_)
        ) {
            self.brain.reset(self.feet());
        }
        if action == Action::Follow && self.app.follow {
            self.app.motion.gesture = None;
        }
        if action == Action::Top {
            self.keep_above(true);
        }
        self.sync_size();
    }
    fn panel_position(&self, width: i32, height: i32) -> (i32, i32) {
        let (w, h) = self.app.dimensions();
        let x = if self.pos.0 + w + width <= self.work.x + self.work.w {
            self.pos.0 + w
        } else {
            self.pos.0 - width
        };
        self.work
            .contain((x, self.pos.1 + h - height), (width, height))
    }
    fn open_settings(&mut self) {
        self.tools.hint = None;
        if self.app.panel_open {
            self.action(Action::Tasks);
        }
        let (x, y) = self.panel_position(settings::WIDTH, settings::HEIGHT);
        self.tools.pages = settings::Pages::new(self.tools.pages.conflicts);
        let sheet = self.tools.pages.sheet(&self.app);
        self.settings = unsafe { Preferences::new(self.win, x, y, &sheet) };
        self.app.panel_open = self.settings.is_some();
        self.press = None;
    }
    fn update_settings(&mut self) {
        let events = self.settings.as_mut().unwrap().events();
        for id in events {
            if self.tools.pages.select(id) {
                self.refresh_settings();
                continue;
            }
            match id {
                settings::CANCEL => {
                    self.action(Action::Tasks);
                    return;
                }
                settings::SAVE => {
                    // Only commit the preview once the complete profile is on disk.
                    let previous = self.app.pet.look;
                    self.app.pet.look = self.app.motion.look;
                    self.save();
                    if !self.save_failed {
                        self.action(Action::Tasks);
                        return;
                    }
                    self.app.pet.look = previous;
                    self.tools.pages.error = true;
                }
                settings::DURATION..=settings::LAST_DURATION => {
                    self.app.pet.focus_minutes = pet::FOCUS_TIMES[id - settings::DURATION];
                    self.save();
                    self.tools.pages.error = self.save_failed;
                }
                settings::SHOT | settings::TODO => {
                    self.open_tool(id);
                    return;
                }
                settings::QUIET
                | settings::HOTKEYS
                | settings::FOCUS
                | settings::TOGGLE_FOCUS
                | settings::END => {
                    let a = match id {
                        settings::QUIET => Action::Quiet,
                        settings::HOTKEYS => Action::Hotkeys,
                        settings::FOCUS => Action::Focus(self.app.pet.focus_minutes),
                        settings::TOGGLE_FOCUS => Action::ToggleFocus,
                        _ => Action::Cancel,
                    };
                    self.action(a);
                    if id == settings::HOTKEYS {
                        self.tools.pages.conflicts =
                            platform::tools::hotkeys(self.win, self.app.pet.hotkeys);
                    }
                    self.save();
                    self.tools.pages.error = self.save_failed;
                }
                _ => settings::choose(&mut self.app.motion.look, id),
            }
            self.refresh_settings();
        }
    }
    fn handle(&mut self, e: Input) {
        match e {
            Input::Pointer {
                kind,
                button,
                local: (x, y),
                root,
            } => {
                let scale = self.app.scale();
                self.app.mouse = (x / scale, y / scale);
                self.app.hovered = true;
                if kind == 1 {
                    if self.app.panel_open {
                        // The first click on the cat only dismisses the editor.
                        self.press = None;
                        self.action(Action::Tasks);
                        return;
                    }
                    if button == 1 {
                        platform::position(self.win, &mut self.pos);
                        self.press = Some(Press {
                            root,
                            win: self.pos,
                            action: self.app.button(button),
                            last_x: root.0,
                        })
                    } else if !self.app.drag {
                        if let Some(a) = self.app.button(button) {
                            self.action(a)
                        }
                    }
                } else if kind == 0 {
                    if let Some(p) = self.press.as_mut() {
                        if matches!(p.action, Some(Action::Care(_) | Action::ToggleFocus))
                            || (p.action.is_none()
                                && self.app.pet.focus.is_some()
                                && self.app.hunt.is_none())
                        {
                            let (dx, dy) = (root.0 - p.root.0, root.1 - p.root.1);
                            if self.app.drag || dx.abs() + dy.abs() >= 5 {
                                self.app.drag = true;
                                self.app.motion.tug((root.0 - p.last_x) as f64 / scale);
                                p.last_x = root.0;
                                let pos = (p.win.0 + dx, p.win.1 + dy);
                                self.work = area(Some(root));
                                self.move_to(pos);
                            }
                        }
                    }
                } else if button == 1 {
                    if let Some(p) = self.press.take() {
                        if self.app.drag {
                            self.app.drag = false;
                            self.app.motion.drop_paws();
                            self.remember();
                            self.brain.instinct.cancel();
                        } else if let Some(a) = p.action {
                            if self.app.button(button) == Some(a) {
                                self.action(a)
                            }
                        }
                    }
                }
            }
            Input::Leave => {
                self.app.hovered = false;
                self.app.mouse = (-1., -1.);
            }
            Input::Blur => {
                self.app.left = false;
                self.app.right = false;
            }
            Input::Tool(id) => self.open_tool(id),
            Input::OpenSettings | Input::Key(44, true, true) => self.open_settings(),
            Input::OpenTasks => {
                if self.settings.is_some() {
                    self.action(Action::Tasks);
                }
                if !self.app.panel_open {
                    self.action(Action::Tasks);
                }
            }
            #[cfg(windows)]
            Input::Close => self.app.quit = true,
            Input::Key(code, down, ctrl) => {
                if self.app.game.is_some() && matches!(code, 0xff51 | 97 | 0xff53 | 100) {
                    if matches!(code, 0xff51 | 97) {
                        self.app.left = down
                    } else {
                        self.app.right = down
                    }
                } else if down {
                    if let Some(a) = self.app.key(code, ctrl) {
                        self.action(a)
                    }
                }
            }
        }
    }
    fn feet(&self) -> Point {
        let z = self.app.scale();
        Point::new(self.pos.0 as f64 + 124. * z, self.pos.1 as f64 + 230. * z)
    }
    fn behavior(&mut self, dt: f64, cursor: Option<Point>) {
        let z = self.app.scale();
        let t = self.app.motion.t;
        if self.app.game.is_some()
            || self.app.hunt.is_some()
            || self.app.drag
            || (self.press.is_some() && !self.brain.seated())
        {
            self.brain.reset(self.feet());
            self.app.motion.subpixel = (0., 0.);
            self.app.motion.pads = None;
            self.app.motion.cat.ease(Default::default(), dt);
            self.app.motion.drive(dt, 0., 0., 0.);
            self.app.motion.grounded();
            self.app.motion.perch = 0.;
            self.app.motion.sniff = 0.;
            self.app.attention = None;
            return;
        }
        if t >= self.monitor_at {
            self.monitor_at = t + 2.;
            self.work = area(Some((
                self.pos.0 + (124. * z) as i32,
                self.pos.1 + (130. * z) as i32,
            )));
        }
        let f = self.work.field(z);
        let request = std::mem::take(&mut self.app.perch_request);
        let blocked =
            self.app.pet.sleeping || self.app.pet.focus.is_some() || self.app.clock.visible();
        if request && !blocked {
            self.app.motion.gesture = None
        }
        // Use a single most recent pointer sample. It is never written to the save file.
        let input = behavior::Input {
            home: if self.app.pet.quiet {
                self.app
                    .pet
                    .pos
                    .map(|(x, y)| Point::new(x as f64, y as f64 - 18. * z))
            } else {
                None
            },
            enabled: self.app.pet.walk
                && !self.capturing()
                && !self.app.panel_open
                && self.press.is_none(),
            follow: self.app.follow && !self.app.panel_open,
            hovered: self.app.hovered,
            blocked: blocked || self.app.motion.gesture.is_some() && !self.brain.seated(),
            request,
            needs: Some(Needs::new(&self.app.pet, self.hour)),
        };
        let choosing = input.enabled
            && !input.follow
            && !input.hovered
            && !input.blocked
            && self.brain.choosing_ledge();
        let watching = self.brain.watching();
        if !self.app.pet.quiet
            && !blocked
            && (request || (watching || choosing) && t >= self.scan_at)
        {
            // A social interaction can hold Idle just before a decision.
            // Only actively approached or occupied ledges need fast scans.
            self.scan_at = t + if self.brain.seated() {
                0.12
            } else if watching || request {
                0.075
            } else {
                0.85
            };
            self.ledges = self.scanner.scan(platform::native_window(self.win), f);
        }
        self.brain
            .step(dt, f, cursor, &self.ledges, &mut self.app.motion, input);
        if !watching && self.brain.watching() {
            self.scan_at = t + 0.075;
        }
        let p = self.brain.pos;
        let next = (
            (p.x - 124. * z).round() as i32,
            (p.y - 230. * z).round() as i32,
        );
        if next != self.pos {
            self.move_to(next)
        }
        // Native desktops move windows in integer units. Render the remaining fraction
        // inside the surface, so a supporting paw stays on the same pixel.
        self.app.motion.subpixel = (
            ((p.x - self.pos.0 as f64) / z - 124.).clamp(-0.7, 0.7),
            ((p.y - self.pos.1 as f64) / z - 230.).clamp(-0.7, 0.7),
        );
        self.app.attention = self.brain.look().map(|target| {
            (
                (target.x - self.pos.0 as f64) / z,
                (target.y - self.pos.1 as f64) / z,
            )
        });
        self.app.dirty |= self.brain.instinct.apply(&mut self.app.pet);
    }
    fn state(&self) -> &'static str {
        use crate::motion::Gesture::*;
        if self.settings.is_some() {
            return match self.tools.pages.tab {
                settings::HELP => "查看快捷键",
                settings::TOOLS => "使用工作工具",
                _ => "挑选新外观",
            };
        }
        if self.app.panel_open {
            return "陪你整理待办";
        }
        if self.app.drag {
            return "被抱起来";
        }
        if self.app.game.is_some() || self.app.hunt.is_some() {
            return "一起玩游戏";
        }
        if let Some(timer) = self.app.pet.focus {
            return if timer.paused > 0 {
                "专注暂停"
            } else {
                "趴在专注钟上"
            };
        }
        if self.app.pet.sleeping {
            return "睡觉";
        }
        if let Some((g, _)) = self.app.motion.gesture {
            return match g {
                Snack => "吃饭",
                Groom => "洗脸",
                Scratch(_) => crate::instinct::Activity::Scratch.name(),
                Stretch => "伸懒腰",
                Yawn => "打哈欠",
                Rub => "蹭蹭你的手",
                Wave => "抬爪",
                Leap => "起跳",
                Yarn => "玩毛线球",
                Bath => "洗澡",
                Celebrate => "庆祝",
            };
        }
        if !self.app.pet.walk && !self.brain.watching() {
            return "原地休息";
        }
        self.brain.activity()
    }
    fn publish_state(&mut self) {
        // One current label in the already locked file. No history or mouse coordinates.
        let current = self.state();
        if self.last_activity != current {
            let bytes = current.as_bytes();
            if self
                .lock
                .rewind()
                .and_then(|_| self.lock.write_all(bytes))
                .and_then(|_| self.lock.set_len(bytes.len() as u64))
                .is_ok()
            {
                self.last_activity = current;
            }
        }
    }
    // Every exit, including a tray close with the frame clock stopped, goes
    // through this final write while this process still owns the profile.
    fn shutdown(&mut self) {
        if !self.app.pet.quiet {
            self.remember();
        }
        self.save();
        if self.app.pet.hotkeys {
            platform::tools::hotkeys(self.win, false);
        }
        let _ = self.lock.set_len(0);
    }
    fn update(&mut self, time: i64) {
        let dt = self.frame.delta(time);
        let events = EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()));
        let now = now();
        if now != self.app.now {
            (self.day, self.hour) = calendar()
        }
        let track = !self.capturing()
            && !self.app.panel_open
            && if self.app.game.is_some() {
                !self.app.paused
            } else {
                self.app.pet.walk
                    && !self.app.pet.quiet
                    && !self.app.pet.sleeping
                    && self.app.pet.focus.is_none()
            };
        let cursor = if track { Self::cursor() } else { None };
        if let Some((g, p)) = self.app.game.as_mut().zip(cursor) {
            let x = p.x - self.pos.0 as f64;
            let y = p.y - self.pos.1 as f64;
            if !self.app.left
                && !self.app.right
                && !self.app.paused
                && (0.0..404.).contains(&x)
                && (0.0..510.).contains(&y)
            {
                g.motion(x)
            }
        }
        let focused = self.app.pet.focus.is_some();
        self.app.tick(dt, now, self.day);
        if focused && self.app.pet.focus.is_none() {
            self.refresh_settings();
            if !self.capturing() {
                self.hint("专注完成，休息一下吧");
            }
        }
        self.tools_tick();
        self.sync_size();
        for e in events {
            self.handle(e)
        }
        if self.settings.is_some() {
            self.update_settings();
        } else if self.app.panel_open && self.tasks.as_mut().is_some_and(|n| !n.update()) {
            self.action(Action::Tasks);
        }
        self.behavior(dt, cursor);
        if !self.capturing() {
            self.keep_above(false);
        }
        self.publish_state();
        if self.app.quit {
            platform::quit();
            return;
        }
        if self.app.dirty {
            self.save()
        }
        self.redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_uses_every_display_tick() {
        for hz in [60, 90, 120, 144] {
            let mut clock = FrameClock::default();
            assert_eq!(clock.delta(1_000_000), 0.);
            let mut t = 0.;
            for i in 1..=hz {
                let dt = clock.delta(1_000_000 + 1_000_000 * i / hz);
                assert!((dt - 1. / hz as f64).abs() < 0.000001);
                t += dt;
            }
            assert!((t - 1.).abs() < 1e-6);
            assert_eq!(clock.delta(90_000_000), 0.25);
        }
    }

    #[test]
    fn multi_monitor_bounds() {
        let r = Area {
            x: -1920,
            y: 24,
            w: 1920,
            h: 1056,
        };
        assert_eq!(r.contain((-3000, 0), (420, 598)), (-1920, 24));
        assert_eq!(r.contain((30, 900), (420, 598)), (-420, 482))
    }
}

// Ignore a stale label after a crash. Only an active instance holds
// an exclusive lock, and the label is overwritten rather than appended.
/// A read-only snapshot for people who want numbers without an on-screen HUD.
pub fn status() -> io::Result<()> {
    use crate::pet::{HATS, TASKS, TREASURES, TRIPS};
    let now = now();
    let (day, _) = calendar();
    let mut p = Pet::load(&pet::save_path(), now, day)?;
    p.tick(now, day);
    let activity = live_activity();
    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(
        output,
        "糯米  Lv.{}  经验 {}/100  星币 {}  {}",
        p.level(),
        p.xp % 100,
        p.coins,
        if p.sleeping {
            "熟睡中"
        } else if activity.as_deref() == Some(crate::instinct::Activity::Doze.name()) {
            "小憩中"
        } else {
            "醒着"
        }
    )?;
    writeln!(
        output,
        "饱腹 {}  心情 {}  体力 {}  清洁 {}",
        p.food, p.joy, p.energy, p.clean
    )?;
    writeln!(
        output,
        "置顶 {}  散步 {}  大小 {}",
        p.top,
        p.walk,
        ["小", "中", "大"][p.size]
    )?;
    writeln!(output, "禁止跟随 {}  全局快捷键 {}", p.quiet, p.hotkeys)?;
    if let Some(label) = activity {
        writeln!(output, "正在做什么  {label}")?;
    }
    writeln!(output, "累计专注 {} 分钟", p.focused)?;
    if let Some(f) = p.focus {
        let left = f.left(now);
        writeln!(
            output,
            "{}  {:02}:{:02}",
            if f.paused > 0 {
                "已暂停"
            } else {
                "专注中"
            },
            left / 60,
            left % 60
        )?;
    }
    if let Some((i, t)) = p.trip {
        writeln!(
            output,
            "旅行  {}  剩余 {} 秒  到达后按 U 收取",
            TRIPS[i].0,
            t.saturating_sub(now)
        )?;
    }
    write!(output, "收藏  ")?;
    for (i, name) in TREASURES.iter().enumerate() {
        if p.souvenir & (1 << i) != 0 {
            write!(output, " {name}")?;
        }
    }
    writeln!(output)?;
    for (i, (label, cost, level)) in HATS.iter().enumerate() {
        let s = if p.hat == i + 1 {
            "穿戴中".into()
        } else if p.owned & (1 << i) != 0 {
            "已拥有".into()
        } else {
            format!("Lv.{level} · {cost} 星币")
        };
        writeln!(output, "F{} {label}  {s}", i + 1)?;
    }
    for (i, (name, n, _)) in TASKS.iter().enumerate() {
        writeln!(
            output,
            "{}  {}/{}  {}",
            name,
            p.daily[i].min(*n),
            n,
            if p.ready(i) {
                "可领取"
            } else if p.claimed & (1 << i) != 0 {
                "已领取"
            } else {
                "进行中"
            }
        )?;
    }
    for (i, (name, desc)) in crate::game::GAMES.iter().enumerate() {
        writeln!(output, "{} {name}  最佳 {}  {desc}", i + 1, p.records[i])?;
    }
    match output.flush() {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}
