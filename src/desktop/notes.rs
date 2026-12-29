//! Native Unicode controls keep text composition and clipboard handling in Windows.
//! Signals enqueue commands so no callback ever aliases the live task list.
use crate::{
    desktop::platform::{api::*, register, show_error},
    draw::Ptr,
    tasks::{Change, List},
};
use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::{null, null_mut},
};
pub const WIDTH: i32 = 404;
pub const HEIGHT: i32 = 420;
const CLOSE: usize = 101;
const SAVE: usize = 102;
const CHECK: usize = 103;
const EDIT: usize = 104;
const REMOVE: usize = 105;
const UNDO: usize = 106;
const CANCEL: usize = 107;
const ROWS: usize = 108;
const EXIT: usize = 110;
const LB_RESETCONTENT: u32 = 0x184;
const LB_GETCURSEL: u32 = 0x188;
const LB_ADDSTRING: u32 = 0x180;
const LB_SETCURSEL: u32 = 0x186;
const EM_SETSEL: u32 = 0xb1;
thread_local! {static COMMANDS:RefCell<Vec<usize>>=const{RefCell::new(Vec::new())};}

fn enqueue(cmd: usize) {
    COMMANDS.with(|q| q.borrow_mut().push(cmd));
}
unsafe extern "system" fn panel(w: Ptr, id: u32, a: usize, b: isize) -> isize {
    match id {
        WM_CLOSE => enqueue(CLOSE),
        WM_ACTIVATE if a & 65535 == 0 => enqueue(CLOSE),
        WM_COMMAND => {
            let (control, event) = (a & 65535, a >> 16);
            if control == EXIT && event == 0 {
                crate::desktop::platform::quit();
            } else if control == ROWS && event == 2 {
                enqueue(EDIT);
            } else if (CLOSE..=CANCEL).contains(&control) && event == 0 {
                enqueue(control);
            }
        }
        _ => return DefWindowProcW(w, id, a, b),
    }
    0
}

pub struct Notebook {
    owner: Ptr,
    win: Ptr,
    entry: Ptr,
    listbox: Ptr,
    counter: Ptr,
    note: Ptr,
    save: Ptr,
    cancel: Ptr,
    undo: Ptr,
    font: Ptr,
    path: PathBuf,
    list: List,
    readable: bool,
    order: Vec<usize>,
    editing: Option<usize>,
    draft: String,
}
unsafe fn text(w: Ptr, s: &str) {
    SetWindowTextW(w, wide(s).as_ptr());
}

impl Notebook {
    pub unsafe fn new(owner: Ptr, path: PathBuf) -> Option<Self> {
        if let Err(e) = register("NuomiTasks", panel, 16usize as Ptr) {
            if e.raw_os_error() != Some(1410) {
                // ERROR_CLASS_ALREADY_EXISTS
                show_error(&e.to_string());
                return None;
            }
        }
        let inst = GetModuleHandleW(null());
        let win = CreateWindowExW(
            TOOLWINDOW | 8,
            wide("NuomiTasks").as_ptr(),
            wide("糯米 · 待办清单").as_ptr(),
            POPUP | 0x800000,
            0,
            0,
            WIDTH,
            HEIGHT,
            owner,
            null_mut(),
            inst,
            null_mut(),
        );
        if win.is_null() {
            show_error(&std::io::Error::last_os_error().to_string());
            return None;
        }
        let font = CreateFontW(
            -17,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let control = |class: &str,
                       title: &str,
                       id: usize,
                       style: u32,
                       x: i32,
                       y: i32,
                       width: i32,
                       height: i32| {
            let w = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                0x50000000 | style,
                x,
                y,
                width,
                height,
                win,
                id as Ptr,
                inst,
                null_mut(),
            );
            SendMessageW(w, 0x30, font as usize, 1);
            w
        };
        let button =
            |label: &str, id, x, y, width| control("BUTTON", label, id, 0x10000, x, y, width, 32);
        let counter = control("STATIC", "待办清单", 0, 0, 18, 18, 278, 26);
        button("收起 ×", CLOSE, 302, 12, 82);
        let entry = control("EDIT", "", 109, 0x810080, 18, 59, 273, 31);
        SendMessageW(entry, 0xc5, 300, 0);
        let save = button("添加", SAVE, 302, 58, 82);
        let listbox = control("LISTBOX", "", ROWS, 0xa10101, 18, 105, 366, 202);
        button("切换完成", CHECK, 18, 319, 99);
        button("编辑", EDIT, 126, 319, 68);
        button("删除", REMOVE, 203, 319, 68);
        let undo = button("撤销删除", UNDO, 280, 319, 104);
        let note = control("STATIC", "", 0, 0, 18, 367, 196, 43);
        button("退出糯米", EXIT, 280, 365, 104);
        let cancel = button("取消", CANCEL, 203, 365, 68);
        let data = List::load(&path);
        Some(Self {
            owner,
            win,
            entry,
            listbox,
            counter,
            note,
            save,
            cancel,
            undo,
            font,
            path,
            readable: data.is_ok(),
            list: data.unwrap_or_default(),
            order: vec![],
            editing: None,
            draft: String::new(),
        })
    }
    pub fn open(&mut self, x: i32, y: i32) {
        COMMANDS.with(|q| q.borrow_mut().clear());
        unsafe {
            self.refresh();
            SetWindowPos(self.win, TOPMOST, x, y, WIDTH, HEIGHT, 0x40);
            SetForegroundWindow(self.win);
            SetFocus(self.entry);
        }
    }
    pub fn hide(&mut self) {
        unsafe {
            // Hand focus back on an explicit close only. A click on another
            // application must leave the newly activated window alone.
            if GetForegroundWindow() == self.win {
                SetForegroundWindow(self.owner);
            }
            ShowWindow(self.win, 0);
            SendMessageW(self.listbox, LB_RESETCONTENT, 0, 0);
        }
    }
    pub unsafe fn route(&self, msg: &mut Msg) -> bool {
        if msg.hwnd != self.win && IsChild(self.win, msg.hwnd) == 0 {
            return false;
        }
        if msg.id == WM_KEYDOWN {
            let ctrl = GetKeyState(0x11) < 0;
            match msg.w {
                0x1b => enqueue(CLOSE),
                0x57 if ctrl => enqueue(CLOSE),
                0x51 if ctrl => crate::desktop::platform::quit(),
                0x0d => enqueue(if msg.hwnd == self.listbox { EDIT } else { SAVE }),
                0x20 if msg.hwnd == self.listbox => enqueue(CHECK),
                0x2e if msg.hwnd == self.listbox => enqueue(REMOVE),
                0x09 => return IsDialogMessageW(self.win, msg) != 0,
                _ => return false,
            }
            return true;
        }
        false
    }
    unsafe fn value(&self) -> String {
        let mut buf = vec![0u16; GetWindowTextLengthW(self.entry) as usize + 1];
        let len = GetWindowTextW(self.entry, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len as usize])
    }
    unsafe fn refresh(&mut self) {
        let done = self.list.items.iter().filter(|t| t.done).count();
        text(
            self.counter,
            &format!("待办清单    已完成 {done} / {}", self.list.items.len()),
        );
        SendMessageW(self.listbox, LB_RESETCONTENT, 0, 0);
        self.order.clear();
        for checked in [false, true] {
            for (i, item) in self
                .list
                .items
                .iter()
                .enumerate()
                .filter(|(_, t)| t.done == checked)
            {
                let label = format!(
                    " {}  {}",
                    if checked { "[完成]" } else { "[待办]" },
                    item.text
                );
                SendMessageW(
                    self.listbox,
                    LB_ADDSTRING,
                    0,
                    wide(&label).as_ptr() as isize,
                );
                self.order.push(i);
            }
        }
        if let Some(row) = self
            .editing
            .and_then(|i| self.order.iter().position(|n| *n == i))
        {
            SendMessageW(self.listbox, LB_SETCURSEL, row, 0);
        }
        EnableWindow(
            self.undo,
            (self.editing.is_none() && self.list.removed.is_some()) as i32,
        );
        EnableWindow(self.entry, self.readable as i32);
        EnableWindow(self.save, self.readable as i32);
        ShowWindow(self.cancel, if self.editing.is_some() { 5 } else { 0 });
        text(
            self.save,
            if self.editing.is_some() {
                "保存"
            } else {
                "添加"
            },
        );
        text(
            self.note,
            if !self.readable {
                "读取失败，已保护原文件"
            } else if self.editing.is_some() {
                "回车保存，收起留草稿"
            } else {
                "双击编辑，空格切换完成"
            },
        );
    }
    unsafe fn finish(&mut self) {
        self.editing = None;
        text(self.entry, &self.draft);
        self.draft.clear();
    }
    pub fn update(&mut self) -> bool {
        let events = COMMANDS.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for cmd in events {
            if cmd == CLOSE {
                return false;
            }
            if !self.readable {
                continue;
            }
            unsafe {
                let change = match cmd {
                    SAVE => {
                        let value = self.value();
                        if value.trim().is_empty() {
                            text(self.note, "请先输入待办内容");
                            continue;
                        }
                        Change::Put(self.editing, value)
                    }
                    CANCEL => {
                        self.finish();
                        self.refresh();
                        SetFocus(self.entry);
                        continue;
                    }
                    UNDO if self.editing.is_none() => Change::Undo,
                    EDIT | REMOVE | CHECK => {
                        let row = SendMessageW(self.listbox, LB_GETCURSEL, 0, 0);
                        let Some(&index) = self.order.get(row as usize) else {
                            text(self.note, "请先选择一条待办");
                            continue;
                        };
                        if self.editing.is_some() {
                            text(self.note, "请先保存或取消编辑");
                            continue;
                        }
                        if cmd == EDIT {
                            self.draft = self.value();
                            self.editing = Some(index);
                            text(self.entry, &self.list.items[index].text);
                            self.refresh();
                            SetFocus(self.entry);
                            SendMessageW(self.entry, EM_SETSEL, 0, -1);
                            continue;
                        }
                        if cmd == CHECK {
                            Change::Check(index)
                        } else {
                            Change::Remove(index)
                        }
                    }
                    _ => continue,
                };
                match self.list.apply(change, &self.path) {
                    Ok(()) => {
                        if cmd == SAVE {
                            self.finish();
                        }
                        self.refresh();
                        SetFocus(self.entry);
                    }
                    Err(_) => text(self.note, "保存失败，请检查文件权限"),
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
            DestroyWindow(self.win);
            DeleteObject(self.font);
        }
    }
}
