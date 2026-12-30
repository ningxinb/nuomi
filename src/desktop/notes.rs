//! Windows task editor and appearance preferences. Keep native keyboard focus,
//! text composition and clipboard handling inside the borderless sheet.
use crate::{
    appearance::Appearance,
    desktop::platform::{
        api::*,
        panel::{self, Panel},
        quit,
    },
    draw::{Canvas, Ptr, WHITE},
    kitten,
    motion::Motion,
    settings::{self, Sheet, GREEN, INK, MUTED},
    tasks::{Change, List},
};
use std::{path::PathBuf, ptr::null};

pub struct Preferences(Panel);
impl Preferences {
    pub unsafe fn new(owner: Ptr, x: i32, y: i32, s: &Sheet) -> Option<Self> {
        let mut host = Panel::new(owner, "糯米 · 外观设置", settings::HEIGHT)?;
        host.present(s);
        host.show(x, y, std::ptr::null_mut());
        Some(Self(host))
    }
    pub fn refresh(&mut self, s: &Sheet) {
        self.0.present(s)
    }
    pub fn events(&self) -> Vec<usize> {
        self.0.events()
    }
    pub unsafe fn route(&self, msg: &mut Msg) -> bool {
        self.0.route(msg, settings::SAVE)
    }
}

pub const WIDTH: i32 = settings::WIDTH;
pub const HEIGHT: i32 = 384;
const CLOSE: usize = settings::CANCEL;
const SAVE: usize = settings::SAVE;
const UNDO: usize = 106;
const CANCEL: usize = 107;
const EXIT: usize = 110;
const ROW: usize = 120;
const VISIBLE: usize = 4;
const EM_SETSEL: u32 = 0xb1;

pub struct Notebook {
    host: Panel,
    entry: Ptr,
    font: Ptr,
    path: PathBuf,
    list: List,
    readable: bool,
    look: Appearance,
    order: Vec<usize>,
    first: usize,
    editing: Option<usize>,
    draft: String,
}
unsafe fn text(w: Ptr, s: &str) {
    SetWindowTextW(w, wide(s).as_ptr());
}
fn pencil(c: &Canvas, x: f64, y: f64) {
    c.start(x, y, 1.);
    c.rotate(0.72);
    c.rect(-2.6, -8., 5.2, 3., 1., 0x857b72);
    c.rect(-2.6, -4., 5.2, 10., 0.5, 0x857b72);
    c.poly(&[(-2.6, 7.), (2.6, 7.), (0., 10.)]);
    c.paint(0x857b72);
    c.restore();
}
fn bin(c: &Canvas, x: f64, y: f64) {
    c.start(x, y, 1.);
    let k = 0x857b72;
    c.round(-5., -4., 10., 12., 1.5);
    c.stroke(k, 1.7);
    c.line(-7., -5., 7., -5., k, 2.);
    c.line(-2., -7.5, 2., -7.5, k, 1.7);
    for d in [-1.6, 1.6] {
        c.line(d, -1., d, 5., k, 1.3);
    }
    c.restore();
}
impl Notebook {
    pub unsafe fn new(owner: Ptr, path: PathBuf) -> Option<Self> {
        let host = Panel::new(owner, "糯米 · 待办清单", HEIGHT)?;
        let entry = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            0x50010080,
            48,
            95,
            228,
            22,
            host.win,
            109usize as Ptr,
            GetModuleHandleW(null()),
            std::ptr::null_mut(),
        );
        if entry.is_null() {
            return None;
        }
        let font = panel::font(14, false, false);
        SendMessageW(entry, 0x30, font as usize, 1);
        SendMessageW(entry, 0xc5, 300, 0);
        SendMessageW(entry, 0x1501, 0, wide("记下一件事…").as_ptr() as isize);
        let data = List::load(&path);
        EnableWindow(entry, data.is_ok() as i32);
        Some(Self {
            host,
            entry,
            font,
            path,
            readable: data.is_ok(),
            list: data.unwrap_or_default(),
            look: Appearance::default(),
            order: vec![],
            first: 0,
            editing: None,
            draft: String::new(),
        })
    }
    pub fn open(&mut self, x: i32, y: i32, look: Appearance) {
        self.look = look;
        self.refresh(None);
        unsafe {
            self.host.show(x, y, self.entry);
        }
    }
    pub fn hide(&mut self) {
        self.host.hide();
    }
    pub unsafe fn route(&self, msg: &mut Msg) -> bool {
        if msg.id == WM_KEYDOWN && matches!(msg.w, 0x20 | 0x2e) {
            if let Some(id) = self.host.control(msg.hwnd).filter(|id| *id >= ROW) {
                let row = ROW + (id - ROW) / 3 * 3;
                self.host.command(if msg.w == 0x2e { row + 2 } else { row });
                return true;
            }
        }
        self.host.route(msg, SAVE)
    }
    unsafe fn value(&self) -> String {
        let mut buf = vec![0u16; GetWindowTextLengthW(self.entry) as usize + 1];
        let len = GetWindowTextW(self.entry, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len as usize])
    }
    fn refresh(&mut self, error: Option<&str>) {
        let mut s = Sheet::new(HEIGHT);
        let done = self.list.items.iter().filter(|t| t.done).count();
        let n = self.list.items.len();
        self.order.clear();
        for state in [false, true] {
            self.order.extend(
                self.list
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.done == state)
                    .map(|(i, _)| i),
            );
        }
        self.first = self.first.min(n.saturating_sub(VISIBLE));
        let c = &s.art;
        c.start(19., 25., 1.);
        settings::badge(c, self.look);
        c.restore();
        c.rect(197., 33., 86., 24., 12., 0xe4f2eb);
        c.rect(19., 85., 340., 5., 2.5, 0xeee8df);
        if done > 0 {
            c.rect(19., 85., 340. * done as f64 / n as f64, 5., 2.5, 0x62a796);
        }
        s.label([71, 25, 119, 40], "待办清单", 19, INK, true, false);
        s.label(
            [197, 33, 86, 24],
            &format!("已完成  {done} / {n}"),
            12,
            0x346e65,
            false,
            true,
        );
        s.button(CLOSE, [289, 27, 70, 36], "收起  ×", false);
        let editing = self.editing.is_some();
        let width = if editing { 222 } else { 271 };
        let c = &s.art;
        c.round(19., 101., width as f64, 40., 11.);
        c.outlined(WHITE, 0x4a897d, 1.3);
        if editing {
            pencil(c, 36., 121.);
        } else {
            c.line(31., 121., 43., 121., GREEN, 1.3);
            c.line(37., 115., 37., 127., GREEN, 1.3);
        }
        unsafe {
            SetWindowPos(
                self.entry,
                std::ptr::null_mut(),
                48,
                112,
                width - 39,
                22,
                0x14,
            );
        }
        if editing {
            s.label([248, 101, 42, 40], "取消", 14, MUTED, false, true);
            s.hit(CANCEL, [248, 101, 42, 40], "取消编辑");
        }
        s.button(
            SAVE,
            [297, 101, 62, 40],
            if editing { "保存" } else { "添加" },
            true,
        );
        if n == 0 && self.readable {
            let mut m = Motion::default();
            m.look = self.look;
            m.rest = 1.;
            kitten::cat(&s.art, 189., 255., 0.56, &m, 0);
            s.label(
                [24, 265, 330, 26],
                "清单空空，先伸个懒腰吧",
                14,
                0x7a7168,
                false,
                true,
            );
        }
        for (i, &idx) in self.order.iter().skip(self.first).take(VISIBLE).enumerate() {
            let task = &self.list.items[idx];
            let height = if n >= VISIBLE { 44 } else { 49 };
            let y = 152 + i as i32 * height;
            let cy = (y + height / 2) as f64;
            let c = &s.art;
            if self.editing == Some(idx) {
                c.rect(19., y as f64, 339., (height - 1) as f64, 9., 0xf9efdb);
            }
            let base = (y + height - 1) as f64;
            c.line(19., base, 357., base, 0xeee8df, 1.);
            c.oval(33., cy, 10., 10.);
            if task.done {
                c.paint(0x3f8b78);
                c.line(28., cy, 32., cy + 4., WHITE, 1.7);
                c.line(32., cy + 4., 38., cy - 4., WHITE, 1.7);
            } else {
                c.stroke(0xbaa894, 1.5);
            }
            pencil(c, 310., cy);
            bin(c, 340., cy);
            let id = ROW + i * 3;
            s.hit(
                id,
                [19, y, 31, height],
                if task.done {
                    "标记为未完成"
                } else {
                    "标记为完成"
                },
            );
            s.label(
                [59, y, 233, height],
                &task.text,
                14,
                if task.done { 0x918a83 } else { 0x403931 },
                false,
                false,
            );
            s.hit(id + 1, [50, y, 275, height], &format!("编辑 {}", task.text));
            s.hit(id + 2, [325, y, 29, height], "删除");
        }
        if n > VISIBLE {
            s.art.rect(
                355.,
                152. + 176. * self.first as f64 / n as f64,
                3.,
                (176. * VISIBLE as f64 / n as f64).max(3.),
                1.5,
                0xb5cec5,
            );
        }
        s.art.line(19., 331., 359., 331., 0xebe3d8, 1.);
        s.label([19, 341, 62, 28], "退出糯米", 13, 0x785e50, false, true);
        s.hit(EXIT, [19, 341, 62, 28], "退出糯米");
        let undo = self.list.removed.is_some() && !editing;
        if undo {
            s.label([286, 341, 73, 28], "撤销删除", 13, GREEN, false, true);
            s.hit(UNDO, [286, 341, 73, 28], "撤销删除");
        }
        let error = if self.readable {
            error
        } else {
            Some("读取失败，已保护原文件")
        };
        let hint = if editing {
            "回车保存  ·  收起留草稿"
        } else if n > 0 && done == n {
            "今天的待办都完成啦"
        } else {
            "回车添加  ·  Esc 收起"
        };
        let hint = error.unwrap_or(hint);
        if n > VISIBLE {
            s.hit(panel::UP, [89, 341, 28, 28], "向上滚动");
            s.hit(panel::DOWN, [120, 341, 28, 28], "向下滚动");
            for (x, sign) in [(103., -1.), (134., 1.)] {
                s.art
                    .line(x - 5., 355. - 2. * sign, x, 355. + 3. * sign, GREEN, 1.8);
                s.art
                    .line(x, 355. + 3. * sign, x + 5., 355. - 2. * sign, GREEN, 1.8);
            }
        }
        s.label(
            [
                if undo { 152 } else { 200 },
                341,
                if undo { 132 } else { 159 },
                28,
            ],
            hint,
            12,
            if error.is_some() { 0xae4737 } else { MUTED },
            false,
            true,
        );
        self.host.present(&s);
    }
    unsafe fn finish(&mut self) {
        self.editing = None;
        text(self.entry, &self.draft);
        self.draft.clear();
    }
    pub fn update(&mut self) -> bool {
        for cmd in self.host.events() {
            if cmd == CLOSE {
                return false;
            }
            if cmd == EXIT {
                quit();
                return false;
            }
            if !self.readable {
                continue;
            }
            if cmd == panel::UP || cmd == panel::DOWN {
                self.first = if cmd == panel::UP {
                    self.first.saturating_sub(1)
                } else {
                    self.first + 1
                };
                self.refresh(None);
                continue;
            }
            unsafe {
                let change = match cmd {
                    SAVE => {
                        let value = self.value();
                        if value.trim().is_empty() {
                            self.refresh(Some("请先输入待办内容"));
                            continue;
                        }
                        Change::Put(self.editing, value)
                    }
                    CANCEL => {
                        self.finish();
                        self.refresh(None);
                        SetFocus(self.entry);
                        continue;
                    }
                    UNDO if self.editing.is_none() => Change::Undo,
                    id if id >= ROW => {
                        let Some(&index) = self.order.get(self.first + (id - ROW) / 3) else {
                            continue;
                        };
                        match (id - ROW) % 3 {
                            0 => Change::Check(index),
                            _ if self.editing.is_some() => {
                                self.refresh(Some("请先保存或取消编辑"));
                                continue;
                            }
                            1 => {
                                self.draft = self.value();
                                self.editing = Some(index);
                                text(self.entry, &self.list.items[index].text);
                                self.refresh(None);
                                SetFocus(self.entry);
                                SendMessageW(self.entry, EM_SETSEL, 0, -1);
                                continue;
                            }
                            _ => Change::Remove(index),
                        }
                    }
                    _ => continue,
                };
                let new = matches!(change, Change::Put(None, _));
                match self.list.apply(change, &self.path) {
                    Ok(()) => {
                        if cmd == SAVE {
                            self.finish();
                        }
                        if new {
                            self.first = 0;
                        }
                        self.refresh(None);
                        SetFocus(self.entry);
                    }
                    Err(_) => self.refresh(Some("保存失败，请检查存储")),
                }
                break;
            }
        }
        true
    }
}
impl Drop for Notebook {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.entry);
            DeleteObject(self.font);
        }
    }
}
