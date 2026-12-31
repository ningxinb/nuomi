//! One OCR result per crop. The host owns the native text control, including
//! its undo/selection and scroll state. Hiding the panel preserves edits.
use super::*;
use std::time::{Duration, Instant};

#[derive(Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Empty,
    Pending,
    Reading,
    Ready,
    Error(&'static str),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Recognize,
    CopyAll,
    CopySelected,
}

#[derive(Default)]
pub struct Reader {
    pub(super) visible: bool,
    phase: Phase,
    action: Option<Action>,
    feedback: Option<(&'static str, Instant)>,
}
impl Reader {
    pub(super) fn toggle(&mut self) {
        if self.visible && !matches!(self.phase, Phase::Error(_)) {
            self.visible = false;
            return;
        }
        self.visible = true;
        self.feedback = None;
        if matches!(self.phase, Phase::Empty | Phase::Error(_)) {
            self.phase = Phase::Pending;
        }
    }
    pub fn editing(&self) -> bool {
        self.visible && self.phase == Phase::Ready
    }
    pub fn poll(&mut self, free: bool) -> (Option<Action>, bool) {
        let expired = self
            .feedback
            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_secs(2));
        if expired {
            self.feedback = None;
        }
        if free && self.visible && self.phase == Phase::Pending {
            self.phase = Phase::Reading;
            return (Some(Action::Recognize), true);
        }
        (self.action.take(), expired)
    }
    // Only the active job can own Reading. Changing crop or dismissing the
    // capture resets it, even if a later capture has already requested OCR.
    pub fn complete(&mut self, result: Result<String, &'static str>) -> Option<String> {
        if self.phase != Phase::Reading {
            return None;
        }
        match result {
            Ok(text) => {
                self.phase = Phase::Ready;
                Some(text)
            }
            Err(error) => {
                self.phase = Phase::Error(error);
                None
            }
        }
    }
    pub fn feedback(&mut self, text: &'static str) {
        self.feedback = Some((text, Instant::now()));
    }
    pub(super) fn label(&self) -> &'static str {
        if !self.visible {
            "文字识别"
        } else if matches!(self.phase, Phase::Error(_)) {
            "重新识别"
        } else {
            "收起结果"
        }
    }
}

impl Editor {
    fn panel(&self) -> Option<Area> {
        let a = self.area?;
        if !self.reader.visible {
            return None;
        }
        let (sw, sh) = (self.screen.w, self.screen.h);
        let w = 368.min(sw - 16);
        let h = (a.h + 58).clamp(272, 494).min(sh - 16);
        let y = a.y.clamp(8, sh - h - 8);
        let bar = self.bar(a);
        let right = (a.x + a.w).max(bar.x + bar.w) + 14;
        let left_edge = a.x.min(bar.x) - 14;
        // A slightly narrower field is preferable to covering the source.
        let right_width = w.min(sw - 8 - right);
        if right_width >= 292 {
            return Some(rect(right, y, right_width, h));
        }
        let left_width = w.min(left_edge - 8);
        if left_width >= 292 {
            return Some(rect(left_edge - left_width, y, left_width, h));
        }
        // Wide selection: avoid the toolbar and the resize handles.
        let x = (a.x + a.w - w).clamp(8, sw - w - 8);
        let bottom = (a.y + a.h).max(bar.y + bar.h) + 12;
        let top = a.y.min(bar.y) - h - 50;
        if bottom + h <= sh - 8 {
            return Some(rect(x, bottom, w, h));
        }
        if top >= 8 {
            return Some(rect(x, top, w, h));
        }
        // For full-screen crops, keep the confirmation controls accessible.
        let above = bar.y - 20;
        let below = sh - (bar.y + bar.h) - 20;
        let height = h.min(above.max(below).max(204));
        let y = if above >= below { 8 } else { sh - height - 8 };
        Some(rect(x, y, w, height))
    }
    pub fn text_area(&self) -> Option<Area> {
        if !self.reader.editing() {
            return None;
        }
        let p = self.panel()?;
        Some(rect(p.x + 24, p.y + 58, p.w - 48, p.h - 151))
    }
    fn panel_buttons(&self, p: Area) -> [(Tool, Area); 3] {
        let y = p.y + p.h - 50;
        let w = (p.w - 42) / 2;
        [
            (Fold, rect(p.x + p.w - 46, p.y + 8, 32, 30)),
            (All, rect(p.x + 16, y, w, 36)),
            (Selected, rect(p.x + 26 + w, y, w, 36)),
        ]
    }
    pub(super) fn panel_hit(&self, pt: Point) -> Option<Tool> {
        let p = self.panel()?;
        if !inside(p, pt) {
            return None;
        }
        for (id, b) in self.panel_buttons(p) {
            if inside(b, pt) && (id == Fold || self.reader.editing()) {
                return Some(id);
            }
        }
        Some(Blank)
    }
    pub(super) fn handle_panel(&mut self, id: Tool) {
        match id {
            Read => {
                self.typing = false;
                self.active = None;
                self.reader.toggle();
            }
            Fold => self.reader.visible = false,
            All => self.reader.action = Some(Action::CopyAll),
            Selected => self.reader.action = Some(Action::CopySelected),
            _ => {}
        }
    }
    pub(super) fn paint_reader(&self, c: &impl Painter) {
        let Some(p) = self.panel() else {
            return;
        };
        let (x, y, w, h) = (p.x, p.y, p.w, p.h);
        c.block(rect(x - 1, y - 1, w + 2, h + 2), 15, 0x8da7a2);
        c.block(p, 14, 0xfffdf8);
        c.block(rect(x + 17, y + 15, 4, 17), 2, GREEN);
        c.text(rect(x + 25, y + 6, 76, 34), "识别结果", 16, 0x183f3b, false);
        c.block(rect(x + 14, y + 46, w - 28, h - 128), 9, 0xc3d9d3);
        c.block(rect(x + 15, y + 47, w - 30, h - 130), 8, 0xffffff);
        let ready = self.reader.editing();
        if !ready {
            let (msg, color) = match self.reader.phase {
                Phase::Error(e) => (e, 0xb13a34),
                _ => ("正在本机识别文字…", GREEN),
            };
            c.text(rect(x + 12, y + 46, w - 24, h - 128), msg, 14, color, false);
        }
        let hint = self.reader.feedback.map(|v| v.0).unwrap_or(if ready {
            "可直接编辑，选中文字后按 Ctrl + C 复制"
        } else if matches!(self.reader.phase, Phase::Error(_)) {
            "调整选区后可重新识别"
        } else {
            "仅识别选区原文，不包含文字标注"
        });
        c.text(
            rect(x + 6, y + h - 83, w - 12, 31),
            hint,
            13,
            if self.reader.feedback.is_some() {
                GREEN
            } else {
                0x57736e
            },
            false,
        );
        for (id, b) in self.panel_buttons(p) {
            let hover = inside(b, self.mouse);
            if id == Fold {
                if hover {
                    c.block(b, 7, 0xe6f0eb);
                }
                c.text(b, "×", 21, GREEN, false);
                continue;
            }
            let (bg, fg) = if !ready {
                (0xeff2ed, 0x8f9a96)
            } else if id == All {
                (if hover { 0xcfe7de } else { 0xe4f2ed }, GREEN)
            } else {
                (if hover { 0x18534a } else { GREEN }, 0xffffff)
            };
            c.block(b, 9, bg);
            c.text(
                b,
                if id == All {
                    "复制全文"
                } else {
                    "复制选中"
                },
                14,
                fg,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(w: i32, h: i32, a: Area) -> Editor {
        let mut e = Editor::new(w, h);
        e.area = Some(a);
        e.handle_panel(Read);
        e
    }
    #[test]
    fn right_side_preferred_and_controls_fit_near_screen_edges() {
        let e = sample(1280, 900, rect(27, 81, 527, 157));
        let p = e.panel().unwrap();
        assert_eq!((p.x, p.y), (568, 81));
        let narrow = sample(890, 620, rect(27, 81, 527, 157)).panel().unwrap();
        assert_eq!((narrow.x, narrow.w), (568, 314));
        let e = sample(1280, 900, rect(850, 600, 400, 200));
        let p = e.panel().unwrap();
        assert!(p.x + p.w < 850);
        for a in [
            rect(0, 0, 800, 600),
            rect(40, 490, 726, 100),
            rect(730, 547, 57, 40),
            rect(3, 5, 640, 125),
        ] {
            let e = sample(800, 600, a);
            let p = e.panel().unwrap();
            assert!(p.x >= 0 && p.y >= 0 && p.x + p.w <= 800 && p.y + p.h <= 600);
            let b = e.bar(a);
            assert!(p.x + p.w <= b.x || b.x + b.w <= p.x || p.y + p.h <= b.y || b.y + b.h <= p.y);
        }
    }
    #[test]
    fn result_is_explicitly_copied_and_can_be_folded() {
        let mut e = sample(1280, 900, rect(27, 81, 527, 157));
        assert_eq!(e.reader.poll(true).0, Some(Action::Recognize));
        assert_eq!(
            e.reader.complete(Ok("内容".into())).as_deref(),
            Some("内容")
        );
        assert!(e.text_area().is_some());
        assert_eq!(e.reader.poll(true).0, None);
        for (id, b) in e.panel_buttons(e.panel().unwrap()) {
            let (x, y) = (b.x + 5, b.y + 5);
            e.press(x, y);
            e.release(x, y);
            match id {
                Fold => {
                    assert!(e.text_area().is_none());
                    e.handle_panel(Read);
                    assert!(e.text_area().is_some());
                    assert_eq!(e.reader.poll(true).0, None);
                }
                All => assert_eq!(e.reader.poll(true).0, Some(Action::CopyAll)),
                Selected => assert_eq!(e.reader.poll(true).0, Some(Action::CopySelected)),
                _ => unreachable!(),
            }
            assert_eq!(e.result, None);
        }
    }
    #[test]
    fn resizing_discards_old_completion_and_failed_job_is_retryable() {
        let mut e = sample(1280, 900, rect(27, 81, 527, 157));
        assert_eq!(e.reader.poll(true).0, Some(Action::Recognize));
        e.press(554, 238);
        e.release(610, 300);
        assert!(e.panel().is_none());
        e.handle_panel(Read);
        assert_eq!(e.reader.poll(false).0, None);
        assert!(e.reader.complete(Ok("过时内容".into())).is_none());
        assert_eq!(e.reader.poll(true).0, Some(Action::Recognize));
        assert!(e.reader.complete(Err("未识别到文字")).is_none());
        assert_eq!(e.reader.label(), "重新识别");
        e.handle_panel(Read);
        assert_eq!(e.reader.poll(true).0, Some(Action::Recognize));
    }
}
