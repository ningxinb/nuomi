//! Shared editor on a frozen screen. Positions stay in desktop coordinates;
//! the border, handles, caret and tools never become part of the result.
use super::Area;
use std::cell::Cell;
mod reader;
mod style;
pub use reader::{Action as TextAction, Reader};
pub use style::outline;
use style::Style;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    Cancel,
    Picture,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Type,
    Undo,
    Read,
    Copy,
    Cancel,
    Size(i32),
    Shade(u32),
    Fold,
    All,
    Selected,
    Blank,
}
use Tool::*;
const TOOLS: [(Tool, &str, i32); 5] = [
    (Type, "添加文字", 84),
    (Undo, "撤销", 54),
    (Read, "文字识别", 88),
    (Copy, "确定", 64),
    (Cancel, "取消", 54),
];
const BAR: i32 = 364;
const GREEN: u32 = 0x216e5e;
const ACCENT: u32 = 0x2ad8af;

#[derive(Clone, Copy)]
enum Gesture {
    New,
    Move(Area),
    Resize(Area, i32, i32),
    Label(usize, i32, i32),
    Button(Tool),
}
type Point = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Cross,
    Hand,
    Move,
    Text,
    Horizontal,
    Vertical,
    Diagonal,
    Opposite,
}

struct Note {
    x: i32,
    y: i32,
    style: Style,
    value: String,
    width: Cell<i32>,
}

pub struct Editor {
    screen: Area,
    pub area: Option<Area>,
    pub result: Option<Finish>,
    drag: Option<(Gesture, Point)>,
    mouse: Point,
    typing: bool,
    active: Option<usize>,
    notes: Vec<Note>,
    style: Style,
    pub reader: Reader,
}
fn inside(a: Area, (x, y): Point) -> bool {
    x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h
}
fn handles(a: Area) -> [Point; 8] {
    let (l, r, t, b) = (a.x, a.x + a.w, a.y, a.y + a.h);
    let (x, y) = ((l + r) / 2, (t + b) / 2);
    [
        (l, t),
        (x, t),
        (r, t),
        (l, y),
        (r, y),
        (l, b),
        (x, b),
        (r, b),
    ]
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}
fn between((x, y): Point, (u, v): Point) -> Option<Area> {
    let a = rect(x.min(u), y.min(v), (x - u).abs(), (y - v).abs());
    (a.w >= 2 && a.h >= 2).then_some(a)
}

impl Editor {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            screen: rect(0, 0, w, h),
            area: None,
            result: None,
            drag: None,
            mouse: (-1, -1),
            typing: false,
            active: None,
            notes: vec![],
            style: Style::default(),
            reader: Reader::default(),
        }
    }
    pub fn has_notes(&self) -> bool {
        self.notes.iter().any(|n| !n.value.is_empty())
    }
    pub fn typing(&self) -> bool {
        self.typing && self.result.is_none()
    }
    pub fn finish(&mut self, how: Finish) {
        if self.result.is_none() && (how == Finish::Cancel || self.area.is_some()) {
            self.result = Some(how);
        }
    }
    fn bar(&self, a: Area) -> Area {
        let w = BAR.min(self.screen.w);
        let space = if self.typing { 110 } else { 58 };
        let y = if a.y + a.h + space <= self.screen.h {
            a.y + a.h + 11
        } else if a.y >= space {
            a.y - 57
        } else {
            self.screen.h - 54
        };
        rect((a.x + a.w - w).clamp(0, self.screen.w - w), y.max(0), w, 46)
    }
    fn buttons(&self, a: Area) -> [(Tool, &'static str, Area); 5] {
        let bar = self.bar(a);
        let mut left = 6;
        TOOLS.map(|(id, name, width)| {
            let x = bar.x + left * bar.w / BAR;
            left += width + 2;
            (id, name, rect(x, bar.y + 6, width * bar.w / BAR, 34))
        })
    }
    fn button_at(&self, p: Point) -> Option<Tool> {
        if let Some(tool) = self.panel_hit(p).or_else(|| self.style_hit(self.area?, p)) {
            return Some(tool);
        }
        self.buttons(self.area?)
            .iter()
            .find(|(_, _, b)| inside(*b, p))
            .map(|v| v.0)
    }
    fn hit(&self, p: Point) -> Gesture {
        let Some(a) = self.area else {
            return Gesture::New;
        };
        if let Some(tool) = self.button_at(p) {
            return Gesture::Button(tool);
        }
        let (x, y) = p;
        if inside(rect(a.x - 6, a.y - 6, a.w + 13, a.h + 13), p) {
            let edge = |v: i32, start: i32, n: i32| {
                let d = v - start;
                if d.abs() <= 6 && d <= n / 2 {
                    -1
                } else if (d - n).abs() <= 6 {
                    1
                } else {
                    0
                }
            };
            let (dx, dy) = (edge(x, a.x, a.w), edge(y, a.y, a.h));
            if dx != 0 || dy != 0 {
                return Gesture::Resize(a, dx, dy);
            }
        }
        if inside(a, p) {
            if self.typing {
                for (i, n) in self.notes.iter().enumerate().rev() {
                    if inside(
                        rect(n.x - 2, n.y - 2, n.width.get() + 5, n.style.height() + 4),
                        p,
                    ) {
                        return Gesture::Label(i, n.x, n.y);
                    }
                }
                return Gesture::Label(self.notes.len(), x, y);
            }
            return Gesture::Move(a);
        }
        Gesture::New
    }
    pub fn cursor(&self) -> Cursor {
        let op = self
            .drag
            .map(|v| v.0)
            .unwrap_or_else(|| self.hit(self.mouse));
        match op {
            Gesture::New => Cursor::Cross,
            Gesture::Button(Blank) => Cursor::Cross,
            Gesture::Button(_) => Cursor::Hand,
            Gesture::Resize(_, 0, _) => Cursor::Vertical,
            Gesture::Resize(_, _, 0) => Cursor::Horizontal,
            Gesture::Resize(_, x, y) if x == y => Cursor::Diagonal,
            Gesture::Resize(..) => Cursor::Opposite,
            Gesture::Move(_) => Cursor::Move,
            Gesture::Label(..) => Cursor::Text,
        }
    }
    pub fn press(&mut self, x: i32, y: i32) {
        if self.result.is_some() {
            return;
        }
        let p = (x, y);
        self.mouse = p;
        if self.area.is_some_and(|a| inside(self.bar(a), p)) && self.button_at(p).is_none() {
            return;
        }
        let task = self.hit(p);
        match task {
            Gesture::New => {
                self.reader = Reader::default();
                self.notes.clear();
                self.typing = false;
                self.active = None;
                self.area = None;
            }
            Gesture::Label(i, _, _) => {
                if i == self.notes.len() {
                    if let Some(n) = self.notes.last_mut().filter(|v| v.value.is_empty()) {
                        n.x = x;
                        n.y = y;
                        n.style = self.style;
                    } else {
                        self.notes.push(Note {
                            x,
                            y,
                            style: self.style,
                            value: String::new(),
                            width: Cell::new(0),
                        });
                    }
                    self.active = Some(self.notes.len() - 1);
                } else {
                    self.active = Some(i);
                    self.style = self.notes[i].style;
                }
            }
            _ => {}
        }
        self.drag = Some((task, p));
    }
    pub fn motion(&mut self, x: i32, y: i32) -> bool {
        let old = self.mouse;
        self.mouse = (x, y);
        let Some((op, (u, v))) = self.drag else {
            return self.button_at(old) != self.button_at(self.mouse);
        };
        let (x, y) = self.screen.contain(self.mouse, (0, 0));
        let (dx, dy) = (x - u, y - v);
        if (dx != 0 || dy != 0) && matches!(op, Gesture::Move(_) | Gesture::Resize(..)) {
            self.reader = Reader::default();
        }
        match op {
            Gesture::New => self.area = between((u, v), (x, y)),
            Gesture::Move(a) => {
                let (x, y) = self.screen.contain((a.x + dx, a.y + dy), (a.w, a.h));
                if let Some(old) = self.area {
                    for n in &mut self.notes {
                        n.x += x - old.x;
                        n.y += y - old.y;
                    }
                }
                self.area = Some(Area { x, y, ..a });
            }
            Gesture::Resize(a, h, v) => {
                let mut l = a.x;
                let mut t = a.y;
                let mut r = l + a.w;
                let mut b = t + a.h;
                if h < 0 {
                    l = (l + dx).clamp(0, r - 2);
                } else if h > 0 {
                    r = (r + dx).clamp(l + 2, self.screen.w);
                }
                if v < 0 {
                    t = (t + dy).clamp(0, b - 2);
                } else if v > 0 {
                    b = (b + dy).clamp(t + 2, self.screen.h);
                }
                self.area = between((l, t), (r, b));
            }
            Gesture::Label(_, left, top) => {
                if let (Some(i), Some(a)) = (self.active, self.area) {
                    let n = &mut self.notes[i];
                    (n.x, n.y) = a.contain(
                        (left + dx, top + dy),
                        (n.width.get().max(8), n.style.height()),
                    );
                }
            }
            Gesture::Button(_) => {}
        }
        true
    }
    pub fn release(&mut self, x: i32, y: i32) {
        self.motion(x, y);
        if let Some((Gesture::Button(id), _)) = self.drag.take() {
            if self.button_at((x, y)) == Some(id) {
                match id {
                    Type => {
                        self.reader.visible = false;
                        self.typing = !self.typing;
                        self.active = None;
                    }
                    Undo => self.undo(),
                    Copy => self.finish(Finish::Picture),
                    Read | Fold | All | Selected => self.handle_panel(id),
                    Size(_) | Shade(_) => self.apply_style(id),
                    Blank => {}
                    Cancel => self.finish(Finish::Cancel),
                }
            }
        }
    }
    pub fn undo(&mut self) {
        self.active = None;
        if self.notes.last().is_some_and(|n| n.value.is_empty()) {
            self.notes.pop();
        }
        self.notes.pop();
    }
    pub fn backspace(&mut self) {
        if let Some(i) = self.active {
            self.notes[i].value.pop();
        }
    }
    pub fn insert(&mut self, s: &str) {
        if !self.typing() {
            return;
        }
        let Some(a) = self.area else {
            return;
        };
        let i = *self.active.get_or_insert_with(|| {
            self.notes.push(Note {
                x: a.x + 10,
                y: a.y + 10,
                style: self.style,
                value: String::new(),
                width: Cell::new(0),
            });
            self.notes.len() - 1
        });
        let n = &mut self.notes[i];
        for ch in s.chars().take(1024) {
            if n.value.len() >= 2048 {
                break;
            }
            if matches!(ch, '\t' | '\n') {
                n.value.push(' ');
            } else if !ch.is_control() {
                n.value.push(ch);
            }
        }
    }
    #[cfg(unix)]
    pub fn caret(&self) -> Point {
        self.active.map_or(self.mouse, |i| {
            let n = &self.notes[i];
            (n.x + n.width.get(), n.y + n.style.height() - 2)
        })
    }
}

// Both hosts use their native text layout for the preview and final image.
pub trait Painter {
    fn block(&self, a: Area, r: i32, color: u32);
    fn text(&self, a: Area, s: &str, px: i32, color: u32, annotation: bool) -> i32;
}
impl Editor {
    pub fn annotations(&self, c: &impl Painter, preview: bool) {
        for (i, n) in self.notes.iter().enumerate() {
            let width = if n.value.is_empty() {
                0
            } else {
                c.text(
                    rect(n.x, n.y, 0, n.style.height()),
                    &n.value,
                    n.style.size,
                    n.style.color,
                    true,
                )
            };
            n.width.set(width);
            if preview && self.active == Some(i) {
                c.block(
                    rect(n.x + width, n.y + 1, 2, n.style.height() - 2),
                    0,
                    GREEN,
                );
            }
        }
    }
    pub fn paint(&self, c: &impl Painter, scale: i32) {
        let Some(a) = self.area else {
            let banner = rect((self.screen.w - 348) / 2, 28, 348, 42);
            c.block(banner, 12, 0x143d38);
            c.text(
                banner,
                "拖动选择截图区域     ·     Esc 取消",
                15,
                0xffffff,
                false,
            );
            return;
        };
        for (x, y, w, h) in [
            (a.x - 2, a.y - 2, a.w + 4, 2),
            (a.x - 2, a.y + a.h, a.w + 4, 2),
            (a.x - 2, a.y, 2, a.h),
            (a.x + a.w, a.y, 2, a.h),
        ] {
            c.block(rect(x, y, w, h), 0, ACCENT);
        }
        let editing = matches!(
            self.drag,
            None | Some((Gesture::Button(_), _)) | Some((Gesture::Label(..), _))
        );
        let bar = self.bar(a);
        let dim = format!("{} × {}", a.w * scale, a.h * scale);
        let hint = if self.typing {
            "点击选区输入文字 · 拖动文字可更换位置"
        } else if self.reader.editing() {
            "Enter 换行    Esc 退出"
        } else {
            "Enter 确定    Esc 取消"
        };
        let text = if editing {
            format!("{dim}     {hint}")
        } else {
            dim
        };
        let width = if !editing {
            128
        } else if self.typing {
            380
        } else {
            294
        };
        let x = a.x.clamp(0, (self.screen.w - width).max(0));
        let extra = if self.typing { 52 } else { 0 };
        let y = if a.y >= 38 && (!editing || bar.y >= a.y) {
            a.y - 38
        } else if editing && bar.y < a.y && bar.y >= 34 + extra {
            bar.y - 34 - extra
        } else if editing && bar.y >= a.y && bar.y + bar.h + 36 + extra <= self.screen.h {
            bar.y + bar.h + 6 + extra
        } else {
            (a.y + 9).min((self.screen.h - 30).max(0))
        };
        let tag = rect(x, y, width, 28);
        c.block(tag, 7, 0x183f3b);
        c.text(tag, &text, 13, 0xffffff, false);
        if !editing {
            return;
        }
        for (x, y) in handles(a) {
            c.block(rect(x - 5, y - 5, 10, 10), 3, GREEN);
            c.block(rect(x - 4, y - 4, 8, 8), 2, 0xffffff);
        }
        c.block(
            rect(bar.x - 1, bar.y - 1, bar.w + 2, bar.h + 2),
            12,
            0x8da7a2,
        );
        c.block(bar, 11, 0xfffdf8);
        for (id, title, b) in self.buttons(a) {
            let mut ink = GREEN;
            if id == Copy {
                ink = 0xffffff;
                c.block(
                    b,
                    8,
                    if inside(b, self.mouse) {
                        0x18534a
                    } else {
                        GREEN
                    },
                );
            } else if id == Undo && self.notes.is_empty() {
                ink = 0x999e9a;
            } else if (id == Type && self.typing) || inside(b, self.mouse) {
                c.block(b, 8, 0xdcefe8);
            }
            let label = if id == Type && self.typing {
                "结束标注"
            } else if id == Read {
                self.reader.label()
            } else {
                title
            };
            c.text(b, label, 14, ink, false);
        }
        if self.typing {
            self.paint_style(c, a);
        }
        self.paint_reader(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(editor: &mut Editor, (x, y): Point, (u, v): Point) {
        editor.press(x, y);
        editor.motion((x + u) / 2, (y + v) / 2);
        editor.release(u, v);
    }

    fn click(editor: &mut Editor, id: Tool) {
        let (_, _, b) = editor
            .buttons(editor.area.unwrap())
            .into_iter()
            .find(|(tool, _, _)| *tool == id)
            .unwrap();
        let pos = (b.x + b.w / 2, b.y + b.h / 2);
        drag(editor, pos, pos);
    }

    fn selected() -> Editor {
        let mut editor = Editor::new(800, 600);
        drag(&mut editor, (600, 400), (200, 100));
        assert_eq!(editor.result, None);
        editor
    }

    #[test]
    fn all_handles_resize_only_their_own_edges() {
        let a = selected().area.unwrap();
        assert_eq!((a.x, a.y, a.w, a.h), (200, 100, 400, 300));
        for (x, y) in handles(a) {
            let mut editor = selected();
            drag(&mut editor, (x, y), (x + 20, y + 30));
            let b = editor.area.unwrap();
            assert_eq!(b.x, if x == 200 { 220 } else { 200 });
            assert_eq!(b.y, if y == 100 { 130 } else { 100 });
            assert_eq!(b.x + b.w, if x == 600 { 620 } else { 600 });
            assert_eq!(b.y + b.h, if y == 400 { 430 } else { 400 });
            assert_eq!(editor.result, None);
        }
    }

    #[test]
    fn cancel_and_enter_require_no_mouse_release() {
        let mut editor = Editor::new(800, 600);
        editor.finish(Finish::Picture);
        assert_eq!(editor.result, None);
        editor.press(100, 100);
        editor.motion(200, 300);
        editor.finish(Finish::Cancel);
        editor.finish(Finish::Picture);
        assert_eq!(editor.result, Some(Finish::Cancel));
        let mut editor = selected();
        editor.finish(Finish::Picture);
        assert_eq!(editor.result, Some(Finish::Picture));
    }

    #[test]
    fn notes_follow_movement_can_be_dragged_and_undone() {
        let mut editor = selected();
        click(&mut editor, Type);
        drag(&mut editor, (300, 200), (300, 200));
        editor.insert("标题\n2026!");
        editor.backspace();
        assert_eq!(editor.notes[0].value, "标题 2026");
        drag(&mut editor, (300, 200), (340, 230));
        assert_eq!((editor.notes[0].x, editor.notes[0].y), (340, 230));
        drag(&mut editor, (470, 340), (470, 340));
        editor.insert("第二条");
        click(&mut editor, Undo);
        assert_eq!(editor.notes.len(), 1);
        click(&mut editor, Type);
        drag(&mut editor, (400, 300), (-50, -20));
        assert_eq!((editor.notes[0].x, editor.notes[0].y), (140, 130));
        click(&mut editor, Read);
        assert_eq!(editor.result, None);
        assert_eq!(editor.reader.poll(true).0, Some(TextAction::Recognize));
    }

    #[test]
    fn toolbar_stays_reachable_at_screen_edges() {
        for start in [(790, 580), (0, 0), (12, 540)] {
            let mut editor = Editor::new(800, 600);
            drag(&mut editor, start, (810, 610));
            let a = editor.area.unwrap();
            assert_eq!((a.x + a.w, a.y + a.h), (800, 600));
            for (_, _, b) in editor.buttons(a) {
                assert!(b.x >= 0 && b.y >= 0 && b.x + b.w <= 800 && b.y + b.h <= 600);
            }
            click(&mut editor, Copy);
            assert_eq!(editor.result, Some(Finish::Picture));
        }
    }
}
