use super::*;
use crate::app::App;

pub const LOOK: usize = 30;
pub const TOOLS: usize = 31;
pub const HELP: usize = 32;
pub const GUIDE: usize = 40;
pub const QUIET: usize = 50;
pub const HOTKEYS: usize = 51;
pub const SHOT: usize = 52;
pub const TODO: usize = 54;
pub const FOCUS: usize = 55;
pub const END: usize = 56;
pub const TOGGLE_FOCUS: usize = 57;
pub const DURATION: usize = 60;
pub const LAST_DURATION: usize = DURATION + crate::pet::FOCUS_TIMES.len() - 1;
pub const SHORTCUTS: [(usize, u8); 2] = [(SHOT, b'S'), (TODO, b'N')];

#[derive(Default)]
pub struct Pages {
    pub tab: usize,
    guide: usize,
    pub conflicts: u8,
    pub error: bool,
    pub note: &'static str,
}
impl Pages {
    pub fn new(conflicts: u8) -> Self {
        Self {
            tab: LOOK,
            conflicts,
            ..Self::default()
        }
    }
    pub fn select(&mut self, id: usize) -> bool {
        self.note = "";
        match id {
            LOOK..=HELP => self.tab = id,
            40..=43 => self.guide = id - GUIDE,
            _ => return false,
        }
        true
    }
    pub fn sheet(&self, a: &App) -> Sheet {
        if self.tab != TOOLS && self.tab != HELP {
            return render(a.motion.look, a.pet.hat, self.error);
        }
        let mut s = header(self.tab);
        if self.tab == TOOLS {
            self.tools(&mut s, a);
        } else {
            self.help(&mut s);
        }
        s.art.line(19., 402., 359., 402., 0xebe3d8, 1.);
        let pending = a.motion.look != a.pet.look;
        let hint = if self.error {
            "保存失败，请重试"
        } else if !self.note.is_empty() {
            self.note
        } else if pending {
            "外观尚未保存"
        } else if self.tab == TOOLS {
            "开关和计时立即生效"
        } else {
            "单键操作前请先点击猫咪"
        };
        s.label(
            [19, 410, if pending { 167 } else { 245 }, 34],
            hint,
            12,
            if self.error || !self.note.is_empty() {
                0xa14433
            } else {
                MUTED
            },
            false,
            false,
        );
        if pending {
            s.button(CANCEL, [191, 410, 76, 34], "取消", false);
            s.button(SAVE, [277, 410, 82, 34], "保存", true);
        } else {
            s.button(CANCEL, [277, 410, 82, 34], "关闭", true);
        }
        s
    }
    fn tools(&self, s: &mut Sheet, a: &App) {
        let enabled = a.pet.hotkeys;
        for (id, y, title, sub, on) in [
            (
                QUIET,
                56,
                "禁止跟随    Q",
                "左右各 24 像素，拖动可换位置",
                a.pet.quiet,
            ),
            (
                HOTKEYS,
                120,
                "全局快捷键",
                "关闭后仍可点击下方工具",
                enabled,
            ),
        ] {
            let c = &s.art;
            c.rect(
                19.,
                y as f64,
                340.,
                58.,
                13.,
                if on { 0xe1f1e9 } else { 0xf3f0e8 },
            );
            s.label(
                [32, y + 4, 224, 25],
                title,
                15,
                if on { GREEN } else { INK },
                true,
                false,
            );
            s.label([32, y + 28, 270, 24], sub, 12, MUTED, false, false);
            s.art.rect(
                302.,
                y as f64 + 17.,
                43.,
                24.,
                12.,
                if on { GREEN } else { 0xb9b4ab },
            );
            s.art
                .dot(if on { 333. } else { 314. }, y as f64 + 29., 9., WHITE);
            s.hit(
                id,
                [19, y, 340, 58],
                &format!("{title} · {}", if on { "已开启" } else { "已关闭" }),
            );
        }
        for (i, (title, desc)) in [("区域截图", "标注和识字"), ("待办清单", "记录任务")]
            .iter()
            .enumerate()
        {
            let (id, key) = SHORTCUTS[i];
            let y = 186 + 44 * i as i32;
            s.art.rect(19., y as f64, 340., 40., 10., 0xf4f6f1);
            icon(&s.art, 41., y as f64 + 20., id == TODO);
            s.label([63, y, 83, 40], title, 14, INK, true, false);
            s.label([145, y, 78, 40], desc, 12, MUTED, false, false);
            let busy = self.conflicts & (1 << i) != 0;
            let k = if busy {
                format!("{} 键冲突", key as char)
            } else {
                format!("Ctrl + Alt + {}", key as char)
            };
            s.label(
                [230, y + 6, 119, 28],
                &k,
                13,
                if busy {
                    0xa14433
                } else if enabled {
                    GREEN
                } else {
                    MUTED
                },
                enabled,
                true,
            );
            s.hit(id, [19, y, 340, 40], title);
        }
        s.label(
            [24, 277, 330, 24],
            "标注可调字号和颜色，识别结果可编辑、选中复制",
            13,
            INK,
            false,
            false,
        );
        s.art.line(19., 304., 359., 304., 0xebe3d8, 1.);
        s.art.arc(31., 327., 9., 0., std::f64::consts::TAU);
        s.art.stroke(GREEN, 1.9);
        s.art.line(31., 322., 31., 327., GREEN, 1.9);
        s.art.line(31., 327., 35., 329., GREEN, 1.9);
        s.label([49, 311, 84, 32], "专注钟", 16, INK, true, false);
        if let Some(timer) = a.pet.focus {
            let secs = timer.left(a.now);
            let paused = timer.paused > 0;
            s.label(
                [121, 311, 236, 32],
                "点钟面圆钮或按空格暂停 / 继续",
                12,
                MUTED,
                false,
                false,
            );
            s.label(
                [20, 348, 154, 35],
                &format!(
                    "{}   {:02}:{:02}",
                    if paused { "已暂停" } else { "专注中" },
                    secs / 60,
                    secs % 60
                ),
                16,
                if paused { 0xac5926 } else { GREEN },
                true,
                false,
            );
            s.art.rect(21., 384., 145., 4., 2., 0xdfece6);
            let width = 145. * timer.remaining(a.now);
            if width > 0. {
                s.art.rect(
                    21.,
                    384.,
                    width,
                    4.,
                    2.,
                    if paused { 0xe4994a } else { GREEN },
                );
            }
            s.button(
                TOGGLE_FOCUS,
                [185, 353, 82, 36],
                if paused { "继续" } else { "暂停" },
                true,
            );
            s.button(END, [277, 353, 82, 36], "结束", false);
        } else {
            s.label(
                [129, 311, 228, 32],
                &format!("累计专注 {} 分钟", a.pet.focused),
                13,
                MUTED,
                false,
                false,
            );
            for (i, minutes) in crate::pet::FOCUS_TIMES.into_iter().enumerate() {
                let selected = minutes == a.pet.focus_minutes;
                let x = 19 + 51 * i as i32;
                let area = [x, 353, 47, 36];
                s.art.rect(
                    x as f64,
                    353.,
                    47.,
                    36.,
                    9.,
                    if selected { 0xd8eee6 } else { 0xf2efe7 },
                );
                s.label(
                    area,
                    &minutes.to_string(),
                    15,
                    if selected { GREEN } else { INK },
                    selected,
                    true,
                );
                if selected {
                    s.art
                        .line(x as f64 + 16., 385., x as f64 + 31., 385., GREEN, 2.);
                }
                s.hit(DURATION + i, area, &format!("{minutes} 分钟"));
            }
            s.button(
                FOCUS,
                [231, 353, 128, 36],
                &format!("专注 {} 分钟", a.pet.focus_minutes),
                true,
            );
        }
    }
    fn help(&self, s: &mut Sheet) {
        for (i, name) in ["互动", "行动", "工作", "游戏"].iter().enumerate() {
            let area = [19 + i as i32 * 87, 58, 79, 32];
            s.button(GUIDE + i, area, name, self.guide == i);
        }
        for (i, &(key, desc)) in GUIDE_ROWS[self.guide].iter().enumerate() {
            let y = 100 + 37 * i as i32;
            s.art.rect(19., (y + 4) as f64, 113., 28., 8., 0xe6f3ec);
            s.label([19, y + 4, 113, 28], key, 13, GREEN, true, true);
            s.label([143, y, 220, 36], desc, 13, INK, false, false);
        }
    }
}
pub(super) fn header(tab: usize) -> Sheet {
    let mut s = Sheet::new(HEIGHT);
    art::paw(&s.art, 32., 29., 11., GREEN);
    for (i, t) in ["外观", "功能", "帮助"].iter().enumerate() {
        let x = 54 + i as i32 * 67;
        let sel = tab == LOOK + i;
        if sel {
            s.art.rect(x as f64, 12., 62., 34., 12., 0xddeee6);
        }
        let rect = [x, 12, 62, 34];
        s.label(rect, t, 15, if sel { GREEN } else { MUTED }, sel, true);
        s.hit(LOOK + i, rect, t);
    }
    if tab != LOOK {
        s.label([275, 12, 83, 34], "糯米", 14, GREEN, true, true);
    }
    s
}
fn icon(c: &Canvas, x: f64, y: f64, todo: bool) {
    c.start(x, y, 1.);
    if todo {
        c.round(-8., -9., 16., 18., 3.);
        c.stroke(GREEN, 1.7);
        for y in [-4., 1., 6.] {
            c.line(-4., y, 4., y, GREEN, 1.6);
        }
    } else {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                c.path(x * 4., y * 9.);
                c.to(x * 9., y * 9.);
                c.to(x * 9., y * 4.);
                c.stroke(GREEN, 1.8);
            }
        }
        c.oval(0., 0., 4., 4.);
        c.stroke(GREEN, 1.8);
    }
    c.restore();
}
const GUIDE_ROWS: [&[(&str, &str)]; 4] = [
    &[
        ("轻点 / 双击", "摸摸猫咪或叫醒 / 原地跳跃"),
        ("按住拖动", "抱起移动，松手放下"),
        ("右键 / 中键", "打开待办 / 抬爪招手"),
        ("F / W / P", "喂食 / 洗澡 / 玩毛线球"),
        ("S / A / G", "睡觉或叫醒 / 招手 / 洗脸"),
        ("H", "坐稳后挠靠近鼠标一侧的耳朵"),
        ("Z / V / J", "打哈欠 / 伸懒腰 / 跳跃"),
        ("F1 – F6 / 0", "购买或戴上配饰 / 摘下配饰"),
    ],
    &[
        ("Q", "禁止跟随，再按一次解除"),
        ("C", "持续跟随鼠标，再按一次结束"),
        ("E", "跳上窗沿，趴稳后换窗或跳下"),
        ("禁止跟随时", "C 和 E 停用，拖动可换位置"),
        ("M", "暂停或恢复自主活动"),
        ("T", "恢复窗口置顶"),
        ("+ / −", "放大 / 缩小猫咪"),
        ("Ctrl + ,", "打开设置"),
    ],
    &[
        ("Ctrl + Alt + S", "截图、标注或编辑识别结果"),
        ("Enter / Esc", "确认截图或换行 / 退出截图"),
        ("Ctrl + Alt + N", "快速打开待办清单"),
        ("Ctrl + Z", "撤销最近一条截图标注"),
        ("5 / 6 / 7 / 8", "开始或重置为 5 / 15 / 25 / 45 分钟"),
        ("空格 / Esc", "暂停或继续 / 退出专注（也可按 X）"),
        ("Esc / Ctrl + W", "收起面板，放弃外观预览"),
        ("Ctrl + Q", "保存并退出糯米"),
    ],
    &[
        ("1 / 2", "接星星 / 记忆翻牌（专注时禁用）"),
        ("3 / 4", "钓鱼 / 抓星星（专注时禁用）"),
        ("方向键 / A、D", "接星星时左右移动篮子"),
        ("空格 / P", "钓鱼收竿 / 暂停或继续前三款"),
        ("Esc", "提前结束小游戏"),
        ("B / N / L", "旅行 1 / 5 / 15 分钟"),
        ("U / K", "领取旅行 / 每日任务奖励"),
        ("F1 – F6", "首次购买会花费游戏星币"),
    ],
];
