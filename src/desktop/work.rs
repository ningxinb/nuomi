//! User-invoked tools. Only the selected rectangle goes to a worker, via
//! anonymous pipes. Never persist screenshots or text to a file or log.
use super::*;
use platform::tools;
pub(crate) mod selection;
use selection::{Finish, TextAction};
mod ocr;
#[cfg(unix)]
mod tesseract;
use std::{
    process::{Command, Stdio},
    thread::JoinHandle,
};

#[derive(Default)]
pub(super) struct Work {
    pub pages: settings::Pages,
    pub hint: Option<(tools::Hint, f64)>,
    pub pending: Option<f64>,
    pub selecting: Option<tools::Selector>,
    recognition: Option<JoinHandle<Result<String, &'static str>>>,
    clock: u64,
}

pub(crate) struct Image {
    pub w: i32,
    pub h: i32,
    // Opaque B,G,R,X, top scanline first.
    pub pixels: Vec<u8>,
}
#[cfg(any(test, windows))]
impl Image {
    pub fn bmp(&self) -> Vec<u8> {
        let n = self.pixels.len() as u32;
        let mut out = Vec::with_capacity(n as usize + 54);
        out.extend(b"BM");
        for v in [
            54 + n,
            0,
            54,
            40,
            self.w as u32,
            self.h as u32,
            32 << 16 | 1,
            0,
            n,
            0,
            0,
            0,
            0,
        ] {
            out.extend(v.to_le_bytes());
        }
        for row in self.pixels.chunks_exact(self.w as usize * 4).rev() {
            out.extend(row);
        }
        out
    }
}
fn recognize(img: Image) -> Result<String, &'static str> {
    let page = ocr::prepare(img).ok_or("选区内没有找到文字")?;
    #[cfg(unix)]
    let text = tesseract::read(&page)?;
    #[cfg(windows)]
    let text = {
        use std::os::windows::process::CommandExt;
        let dir = std::env::var_os("SystemRoot").ok_or("找不到 Windows 系统目录")?;
        let mut c =
            Command::new(PathBuf::from(dir).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
        c.creation_flags(0x08000000).args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("ocr.ps1"),
        ]);
        run_ocr(
            c,
            &page.bitmap().bmp(),
            "请检查系统 OCR 语言包与 PowerShell",
        )?
    };
    let value = ocr::tidy(&text);
    if value.is_empty() {
        Err("没有识别到文字，请放大后再试")
    } else {
        Ok(value)
    }
}

fn run_ocr(mut cmd: Command, data: &[u8], missing: &'static str) -> Result<String, &'static str> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| missing)?;
    let sent = child.stdin.take().unwrap().write_all(data);
    let output = child.wait_with_output().map_err(|_| missing)?;
    if !output.status.success() || sent.is_err() {
        return Err(missing);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl Desktop {
    pub(super) fn hint(&mut self, text: &str) {
        let (x, y) = self.work.contain(
            (self.pos.0 + self.canvas.size().0 / 2 - 189, self.pos.1 - 44),
            (378, 40),
        );
        self.tools.hint = tools::hint(self.win, x, y, text).map(|w| (w, self.app.motion.t + 2.6));
    }
    pub(super) fn open_tool(&mut self, id: usize) {
        if self.capturing() || self.app.drag {
            return;
        }
        if self.settings.is_some() && self.app.motion.look != self.app.pet.look {
            self.tools.pages.note = "请先保存或取消外观";
            self.refresh_settings();
            return;
        }
        if id == settings::TODO {
            self.handle(Input::OpenTasks);
            return;
        }
        if self.app.panel_open {
            self.action(Action::Tasks);
        }
        self.tools.hint = None;
        // Allow the compositor to present the desktop without our UI.
        self.tools.pending = Some(self.app.motion.t + 0.18);
        self.press = None;
    }
    pub(super) fn capturing(&self) -> bool {
        self.tools.pending.is_some() || self.tools.selecting.is_some()
    }
    pub(super) fn tools_tick(&mut self) {
        let t = self.app.motion.t;
        if self.tools.hint.as_ref().is_some_and(|h| t > h.1) {
            self.tools.hint = None;
        }
        if let Some(when) = self.tools.pending {
            if t >= when {
                self.tools.pending = None;
                match tools::Selector::open() {
                    Ok(s) => self.tools.selecting = Some(s),
                    Err(msg) => self.hint(msg),
                }
            }
        }
        self.update_capture();
        if self.tools.clock != self.app.now
            && self.settings.is_some()
            && self.tools.pages.tab == settings::TOOLS
        {
            self.tools.clock = self.app.now;
            if self.app.pet.focus.is_some_and(|timer| timer.paused == 0)
                || self.tools.pages.error != self.save_failed
            {
                self.refresh_settings();
            }
        }
    }
    fn update_capture(&mut self) {
        let finished = if self
            .tools
            .recognition
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            Some(
                self.tools
                    .recognition
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or(Err("识别失败，请重试")),
            )
        } else {
            None
        };
        let Some(s) = self.tools.selecting.as_mut() else {
            return;
        };
        if s.done() {
            let mut s = self.tools.selecting.take().unwrap();
            if s.editor(|e| e.result) != Some(Finish::Picture) {
                return;
            }
            let img = s.image(true);
            drop(s);
            self.hint(match img {
                Some(img) if tools::copy_image(self.win, &img) => "图片已复制，可按 Ctrl + V 粘贴",
                Some(_) => "剪贴板忙，请重新截图",
                None => "无法生成图片，请重新截图",
            });
            return;
        }

        // Consume the previous job *before* starting a pending crop. This
        // prevents stale completions from populating a new selection.
        let mut redraw = finished.is_some();
        if let Some(result) = finished {
            if let Some(text) = s.editor(|e| e.reader.complete(result)) {
                s.set_text(&text);
            }
        }
        let (request, expired) = s.editor(|e| e.reader.poll(self.tools.recognition.is_none()));
        match request {
            Some(TextAction::Recognize) => {
                if let Some(img) = s.image(false) {
                    self.tools.recognition = Some(std::thread::spawn(move || recognize(img)));
                } else {
                    s.editor(|e| e.reader.complete(Err("无法读取选区，请重新框选")));
                }
            }
            Some(action) => {
                let selected = action == TextAction::CopySelected;
                let value = s.text(selected);
                let response = if value.is_empty() {
                    if selected {
                        "请先在结果中选中文字"
                    } else {
                        "没有可复制的文字"
                    }
                } else if tools::copy_text(self.win, &value) {
                    if selected {
                        "已复制选中文字"
                    } else {
                        "已复制全文"
                    }
                } else {
                    "剪贴板忙，请重试"
                };
                s.editor(|e| e.reader.feedback(response));
                redraw = true;
            }
            None => {}
        }
        s.sync_result(redraw || expired);
    }
    pub(super) fn refresh_settings(&mut self) {
        if let Some(panel) = self.settings.as_mut() {
            panel.refresh(&self.tools.pages.sheet(&self.app));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bitmap_rows_and_header() {
        let bmp = Image {
            w: 1,
            h: 2,
            pixels: vec![1, 2, 3, 255, 4, 5, 6, 255],
        }
        .bmp();
        assert_eq!(&bmp[54..], &[4, 5, 6, 255, 1, 2, 3, 255]);
        assert_eq!(bmp.len(), 62);
    }
}
