//! Simulation uses wall-clock seconds so closing the window cannot stop a journey.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const FOCUS_TIMES: [u32; 4] = [5, 15, 25, 45];

pub const TRIPS: [(&str, u64, u32, u32); 3] = [
    ("雏菊草坡", 60, 8, 12),
    ("落日海湾", 300, 15, 26),
    ("星光山巅", 900, 24, 50),
];
pub const TREASURES: [&str; 9] = [
    "雏菊",
    "四叶草",
    "野莓",
    "贝壳",
    "海星",
    "珍珠",
    "月牙",
    "水晶",
    "流星",
];
pub const HATS: [(&str, u32, u32); 6] = [
    ("小嫩芽", 0, 1),
    ("蝴蝶结", 45, 1),
    ("荷包蛋", 65, 1),
    ("小王冠", 100, 2),
    ("草莓帽", 130, 3),
    ("魔法帽", 180, 4),
];
pub const TASKS: [(&str, u32, u32); 3] = [
    ("和糯米互动", 5, 15),
    ("完成一局游戏", 1, 20),
    ("带回旅行纪念品", 1, 25),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Care {
    Pet,
    Feed,
    Play,
    Wash,
    Sleep,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Focus {
    pub minutes: u32,
    pub until: u64,
    pub paused: u64,
}
impl Focus {
    pub fn left(self, now: u64) -> u64 {
        let seconds = if self.paused > 0 {
            self.paused
        } else {
            self.until.saturating_sub(now)
        };
        seconds.min(self.minutes as u64 * 60)
    }
    pub fn remaining(self, now: u64) -> f64 {
        self.left(now) as f64 / (self.minutes.max(1) as f64 * 60.)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pet {
    pub look: crate::appearance::Appearance,
    pub food: u32,
    pub joy: u32,
    pub clean: u32,
    pub energy: u32,
    pub sleeping: bool,
    pub coins: u32,
    pub xp: u32,
    pub owned: u32,
    pub hat: usize,
    pub souvenir: u32,
    pub trip: Option<(usize, u64)>,
    pub focus: Option<Focus>,
    pub focus_minutes: u32,
    pub focused: u32,
    pub records: [u32; 3],
    pub daily: [u32; 3],
    pub claimed: u32,
    day: u64,
    last_tick: u64,
    pub walk: bool,
    pub quiet: bool,
    pub hotkeys: bool,
    pub top: bool,
    pub size: usize,
    pub sky: usize,
    pub folded: bool,
    pub pos: Option<(i32, i32)>,
}
impl Pet {
    pub fn new(now: u64, day: u64) -> Self {
        Self {
            look: Default::default(),
            food: 80,
            joy: 92,
            clean: 85,
            energy: 76,
            sleeping: false,
            coins: 60,
            xp: 0,
            owned: 1,
            hat: 1,
            souvenir: 0,
            trip: None,
            focus: None,
            focus_minutes: 25,
            focused: 0,
            records: [0; 3],
            daily: [0; 3],
            claimed: 0,
            day,
            last_tick: now,
            walk: true,
            quiet: false,
            hotkeys: false,
            top: true,
            size: 1,
            sky: 0,
            folded: true,
            pos: None,
        }
    }
    pub fn level(&self) -> u32 {
        self.xp / 100 + 1
    }
    fn add(&mut self, coins: u32, xp: u32) -> String {
        let level = self.level();
        self.xp = self.xp.saturating_add(xp);
        let bonus = if self.level() > level { 20 } else { 0 };
        self.coins = self.coins.saturating_add(coins + bonus);
        if bonus > 0 {
            format!("升到 Lv.{}！额外 +20 星币", self.level())
        } else {
            String::new()
        }
    }
    pub fn tick(&mut self, now: u64, day: u64) -> Vec<String> {
        let mut notes = Vec::new();
        if day > self.day {
            self.day = day;
            self.claimed = 0;
            self.daily = [0; 3];
        }
        if now < self.last_tick {
            self.last_tick = now
        }
        let elapsed = (now - self.last_tick) / 60;
        if elapsed > 0 {
            let m = elapsed.min(60) as u32;
            self.food = self.food.saturating_sub(m).max(5);
            // Use global minute boundaries to avoid losing fractional decay on short ticks.
            let end = self.last_tick / 60 + elapsed;
            let decay = (end / 2 - (end - m as u64) / 2) as u32;
            self.clean = self.clean.saturating_sub(decay).max(self.clean.min(5));
            self.joy = self.joy.saturating_sub(decay).max(5);
            if self.sleeping {
                self.energy = (self.energy + 12 * m).min(100);
                if self.energy == 100 {
                    self.sleeping = false;
                    notes.push("睡饱啦，伸个懒腰～".into());
                }
            } else {
                self.energy = self.energy.saturating_sub(decay).max(self.energy.min(5))
            }
            self.last_tick += elapsed * 60;
        }
        if let Some(f) = self.focus {
            if f.left(now) == 0 {
                self.focus = None;
                self.focused = self.focused.saturating_add(f.minutes);
                let up = self.add(f.minutes * 2, f.minutes);
                notes.push(format!("专注完成！+{} 星币，起来走走吧", f.minutes * 2));
                if !up.is_empty() {
                    notes.push(up)
                }
            }
        }
        // Keep the souvenir until the user unpacks it, including across restarts.
        notes
    }
    pub fn care(&mut self, action: Care) -> String {
        if action == Care::Sleep {
            if self.trip.is_some() {
                return "等我旅行回来再睡吧".into();
            }
            self.sleeping = !self.sleeping;
            return if self.sleeping {
                "呼噜… 每分钟恢复 12 点体力"
            } else {
                "醒啦，早上好呀～"
            }
            .into();
        }
        if self.sleeping {
            return "睡得好香，先叫醒我吧～".into();
        }
        if self.trip.is_some() {
            return "我还在路上，回来再玩吧".into();
        }
        let msg = match action {
            Care::Pet => {
                self.joy = (self.joy + 3).min(100);
                [
                    "咕噜咕噜～",
                    "再摸一下嘛！",
                    "好舒服呀！",
                    "蹭蹭你的手心～",
                    "最喜欢你啦！",
                ][(self.daily[0] % 5) as usize]
            }
            Care::Feed => {
                if self.food >= 100 {
                    return "肚子圆滚滚，吃不下啦".into();
                }
                self.food = (self.food + 28).min(100);
                self.energy = (self.energy + 4).min(100);
                "小鱼干真香！"
            }
            Care::Play => {
                if self.energy < 8 {
                    return "有点困，先让我睡一会吧".into();
                }
                self.energy -= 8;
                self.clean = self.clean.saturating_sub(5);
                self.joy = (self.joy + 20).min(100);
                "毛线球，别跑！"
            }
            Care::Wash => {
                if self.clean >= 100 {
                    return "已经香喷喷啦！".into();
                }
                self.clean = 100;
                "好多彩虹泡泡！"
            }
            Care::Sleep => unreachable!(),
        };
        self.daily[0] = self.daily[0].saturating_add(1);
        let up = self.add(0, if action == Care::Pet { 1 } else { 4 });
        if up.is_empty() {
            msg.into()
        } else {
            up
        }
    }
    pub fn start_trip(&mut self, i: usize, now: u64) -> String {
        if self.trip.is_some() {
            return "已经出发啦！".into();
        }
        if self.sleeping {
            return "睡醒后再出发吧".into();
        }
        let (name, duration, cost, _) = TRIPS[i];
        if self.energy < cost {
            return "体力不足，睡一会再来吧".into();
        }
        if self.food < 15 {
            return "肚子饿啦，先喂我吃饭吧".into();
        }
        self.energy -= cost;
        self.food -= 10;
        self.trip = Some((i, now + duration));
        format!("出发去{name}！")
    }
    pub fn unpack(&mut self, now: u64, seed: u32) -> String {
        let (i, _) = match self.trip {
            Some(t) if now >= t.1 => t,
            _ => return "还在路上哦～".into(),
        };
        self.trip = None;
        let mut k = i * 3 + (seed % 3) as usize;
        for _ in 0..3 {
            if self.souvenir & (1 << k) == 0 {
                break;
            }
            k = i * 3 + (k + 1) % 3;
        }
        let is_new = self.souvenir & (1 << k) == 0;
        self.souvenir |= 1 << k;
        let reward = TRIPS[i].3 + if is_new { 0 } else { 10 };
        self.daily[2] = self.daily[2].saturating_add(1);
        let up = self.add(reward, 15);
        if !up.is_empty() {
            return format!("带回{} · {up}", TREASURES[k]);
        }
        format!(
            "带回{}{} · +{reward} 星币",
            if is_new { "新收藏 · " } else { "" },
            TREASURES[k]
        )
    }
    pub fn focus_toggle(&mut self, now: u64) {
        if let Some(f) = &mut self.focus {
            if f.paused > 0 {
                f.until = now + f.paused;
                f.paused = 0
            } else {
                f.paused = f.left(now)
            }
        }
    }
    pub fn wear(&mut self, i: usize) -> String {
        if i == 0 || self.hat == i {
            self.hat = 0;
            return "清清爽爽～".into();
        }
        let (name, cost, level) = HATS[i - 1];
        if self.owned & (1 << (i - 1)) == 0 {
            if self.level() < level {
                return format!("升到 Lv.{level} 就能解锁啦");
            }
            if self.coins < cost {
                return "星币不够，去乐园玩一局吧".into();
            }
            self.coins -= cost;
            self.owned |= 1 << (i - 1);
        }
        self.hat = i;
        format!("戴上{name}啦！")
    }
    pub fn hunt_reward(&mut self) -> String {
        self.daily[1] = self.daily[1].saturating_add(1);
        self.joy = (self.joy + 8).min(100);
        let up = self.add(8, 5);
        if up.is_empty() {
            "全抓到啦！+8 星币".into()
        } else {
            up
        }
    }
    pub fn game_result(&mut self, i: usize, score: u32) -> u32 {
        self.records[i] = self.records[i].max(score);
        self.daily[1] = self.daily[1].saturating_add(1);
        self.joy = (self.joy + 10).min(100);
        let reward = (score / 3 + 5).min(45);
        let old = self.level();
        self.add(reward, 12);
        reward + if self.level() > old { 20 } else { 0 }
    }
    pub fn claim(&mut self, i: usize) -> String {
        if self.claimed & (1 << i) != 0 {
            return "今天已经领取啦".into();
        }
        let (_, n, coins) = TASKS[i];
        if self.daily[i] < n {
            return "继续加油，马上就好！".into();
        }
        self.claimed |= 1 << i;
        let up = self.add(coins, 5);
        if up.is_empty() {
            format!("+{coins} 星币 · +5 经验")
        } else {
            up
        }
    }
    pub fn ready(&self, i: usize) -> bool {
        self.daily[i] >= TASKS[i].1 && self.claimed & (1 << i) == 0
    }
}

pub fn save_path() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    #[cfg(unix)]
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()))
                .join(".local/share")
        });
    base.join("nuomi/pet.txt")
}
impl Pet {
    fn encode(&self) -> String {
        let mut out = String::from("nuomi-v1\n");
        out.push_str(&format!(
            "breed={}\ncoat={}\n",
            self.look.breed as usize,
            self.look.color()
        ));
        macro_rules! write_fields {
            ($($k:ident),*)=>{$(out.push_str(&format!("{}={}\n",stringify!($k),self.$k));)*}
        }
        write_fields!(
            food,
            joy,
            clean,
            energy,
            sleeping,
            coins,
            xp,
            owned,
            hat,
            souvenir,
            focused,
            focus_minutes,
            claimed,
            day,
            last_tick,
            walk,
            quiet,
            hotkeys,
            top,
            size,
            sky,
            folded
        );
        for i in 0..3 {
            out.push_str(&format!(
                "record{i}={}\ndaily{i}={}\n",
                self.records[i], self.daily[i]
            ))
        }
        if let Some((i, t)) = self.trip {
            out.push_str(&format!("trip={i}\nreturn={t}\n"))
        }
        if let Some(f) = self.focus {
            out.push_str(&format!(
                "focus={}\nuntil={}\npaused={}\n",
                f.minutes, f.until, f.paused
            ))
        }
        if let Some((x, y)) = self.pos {
            out.push_str(&format!("x={x}\ny={y}\n"))
        }
        out
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, self.encode())?;
        fs::rename(tmp, path)
    }
    pub fn load(path: &Path, now: u64, day: u64) -> io::Result<Self> {
        let data = fs::read_to_string(path)?;
        Self::decode(&data, now, day)
    }
    fn decode(data: &str, now: u64, day: u64) -> io::Result<Self> {
        let mut lines = data.lines();
        if lines.next() != Some("nuomi-v1") {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "存档版本不匹配"));
        }
        let fields: std::collections::HashMap<_, _> =
            lines.filter_map(|line| line.split_once('=')).collect();
        let mut p = Pet::new(now, day);
        let choice = |key: &str| fields.get(key).and_then(|v| v.parse().ok()).unwrap_or(0);
        p.look = crate::appearance::Appearance::new(choice("breed"), choice("coat"));
        macro_rules! read_fields {
            ($($k:ident),*)=>{$(if let Some(n)=fields.get(stringify!($k)).and_then(|s|s.parse().ok()){p.$k=n;})*}
        }
        read_fields!(
            food,
            joy,
            clean,
            energy,
            sleeping,
            coins,
            xp,
            owned,
            hat,
            souvenir,
            focused,
            focus_minutes,
            claimed,
            day,
            last_tick,
            walk,
            quiet,
            hotkeys,
            top,
            size,
            sky,
            folded
        );
        for n in [&mut p.food, &mut p.clean, &mut p.energy, &mut p.joy] {
            *n = (*n).min(100)
        }
        // Legacy panel state never reopens a window.
        p.folded = true;
        p.size = p.size.min(2);
        p.sky = p.sky.min(2);
        p.hat = p.hat.min(HATS.len());
        p.owned |= 1;
        p.day = p.day.min(day);
        p.souvenir &= 511;
        let get = |key: &str| fields.get(key).and_then(|s| s.parse::<u64>().ok());
        for i in 0..3 {
            p.records[i] = get(&format!("record{i}")).unwrap_or(0) as u32;
            p.daily[i] = get(&format!("daily{i}")).unwrap_or(0) as u32;
        }
        if let Some((i, t)) = get("trip").zip(get("return")) {
            if i < 3 {
                p.trip = Some((i as usize, t.min(now + TRIPS[i as usize].1)))
            }
        }
        if !FOCUS_TIMES.contains(&p.focus_minutes) {
            p.focus_minutes = 25;
        }
        if let Some((minutes, until)) = get("focus").zip(get("until")) {
            if (1..=120).contains(&minutes) {
                p.focus = Some(Focus {
                    minutes: minutes as u32,
                    until: until.min(now + minutes * 60),
                    paused: get("paused").unwrap_or(0).min(minutes * 60),
                });
            }
        }
        let coord = |key: &str| {
            fields
                .get(key)
                .and_then(|s| s.parse::<i32>().ok())
                .map(|n| n.clamp(-100000, 100000))
        };
        p.pos = coord("x").zip(coord("y"));
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_limits_and_sleep() {
        let mut p = Pet::new(0, 0);
        p.tick(86400, 1);
        assert_eq!(p.food, 20);
        assert_eq!(p.energy, 46);
        p.care(Care::Sleep);
        p.tick(87000, 1);
        assert_eq!(p.energy, 100);
        assert!(!p.sleeping);
    }
    #[test]
    fn trip_collection_and_no_double_pay() {
        let mut p = Pet::new(0, 0);
        for i in 1..=3 {
            p.start_trip(0, i * 60);
            let before = p.coins;
            p.unpack(i * 60 + 59, 1);
            assert_eq!(before, p.coins);
            p.unpack(i * 60 + 60, 1);
            p.unpack(i * 60 + 60, 1);
            assert_eq!(before + 12, p.coins);
        }
        assert_eq!(p.souvenir, 7);
    }
    #[test]
    fn old_or_unknown_appearance_keeps_progress() {
        for extra in ["", "breed=88\ncoat=-4\n"] {
            let pet = Pet::decode(&format!("nuomi-v1\nxp=315\n{extra}"), 60, 0).unwrap();
            assert_eq!(pet.look, Default::default());
            assert_eq!(pet.xp, 315);
        }
    }
    #[test]
    fn save_round_trip_and_pause() {
        let mut p = Pet::new(60, 0);
        p.pos = Some((-123, 55));
        p.look = crate::appearance::Appearance::new(3, 1);
        p.quiet = true;
        p.hotkeys = true;
        p.start_trip(1, 60);
        p.focus = Some(Focus {
            minutes: 5,
            until: 360,
            paused: 0,
        });
        p.focus_minutes = 5;
        p.focus_toggle(160);
        p.wear(2);
        p.game_result(1, 45);
        let mut q = Pet::decode(&p.encode(), 110, 0).unwrap();
        assert_eq!(p, q);
        q.tick(500, 0);
        q.focus_toggle(500);
        q.tick(699, 0);
        assert_eq!(q.focused, 0);
        q.tick(700, 0);
        q.tick(900, 0);
        assert_eq!(q.focused, 5);
        assert_eq!(q.coins, p.coins + 10)
    }
    #[test]
    fn dailies_and_shop() {
        let mut p = Pet::new(50, 10);
        p.wear(4);
        assert_eq!(p.hat, 1);
        p.wear(2);
        p.wear(2);
        p.wear(2);
        assert_eq!(p.coins, 15);
        for _ in 0..5 {
            p.care(Care::Pet);
        }
        p.claim(0);
        p.claim(0);
        assert_eq!(p.coins, 30);
        p.tick(55, 11);
        assert_eq!(p.daily, [0; 3]);
        assert_eq!(p.claimed, 0)
    }
}
