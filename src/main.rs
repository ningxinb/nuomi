#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod app;
mod appearance;
mod art;
mod behavior;
mod desktop;
mod draw;
mod focus;
mod game;
mod instinct;
mod kitten;
mod motion;
#[cfg_attr(windows, path = "desktop/notes.rs")]
mod notebook;
mod pet;
mod raster;
mod scratch;
mod settings;
#[cfg(test)]
mod showcase;
mod stride;
mod tasks;
mod ui;
mod windows;

fn main() {
    #[cfg(windows)]
    desktop::platform::attach_console();
    let result = match std::env::args().nth(1).as_deref() {
        Some("--preview") => {
            let mut app = app::App::new(pet::Pet::new(0, 1), 0);
            app.motion.t = 1.5;
            let c = draw::Canvas::new(744, 744);
            ui::draw(&c, &app);
            c.png(
                &std::env::args()
                    .nth(2)
                    .unwrap_or_else(|| "nuomi.png".to_owned()),
            );
            Ok(())
        }
        Some("--status") => desktop::status(),
        Some("--help" | "-h") => {
            println!("糯米 · 无边框桌宠\nnuomi  启动\nnuomi --status  查看当前行为和存档\nnuomi --preview [文件.png]  导出透明预览\n\n轻划额头可以抚摸糯米。右键展开待办，回车添加或保存，点外面、Esc 或 Ctrl+W 收起并暂留草稿。\n点猫后操作，Ctrl+, 设置和帮助，Q 禁止跟随，Ctrl+Q 退出，Esc 退出游戏或专注。\nF 喂食  W 洗澡  P 毛线球  S 趴睡  G 洗脸  Z 哈欠  J 跳跃  V 伸腰  A 招手  H 后爪挠耳\n1-4 小游戏（专注时禁用）  5-8 开始或重置专注  空格或点击钟面圆钮暂停/继续  Esc 或 X 退出专注\nF1-F6 购买/换装  0 摘下  B/N/L 旅行  U 拆背包  K 领奖\nM 自主活动  C 跟随鼠标  E 跳上窗沿或换窗  T 恢复置顶  +/- 大小");
            Ok(())
        }
        _ => desktop::run(),
    };
    if let Err(e) = result {
        #[cfg(unix)]
        eprintln!("糯米：{e}");
        #[cfg(windows)]
        desktop::platform::show_error(&e.to_string());
        std::process::exit(1)
    }
}

#[test]
#[ignore = "export preview images to NUOMI_FRAMES"]
fn render_demo() {
    use motion::Gesture::*;
    let dir = std::env::var("NUOMI_FRAMES").unwrap();
    let mut a = app::App::new(pet::Pet::new(0, 1), 0);
    let c = draw::Canvas::new(248, 248);
    for i in 0..300 {
        let m = &mut a.motion;
        match i {
            14 => m.play(Wave),
            60 => m.play(Leap),
            89 => m.play(Groom),
            157 => m.play(Yawn),
            203 => a.pet.sleeping = true,
            245 => {
                a.pet.sleeping = false;
                m.play(Stretch)
            }
            _ => (),
        }
        m.step(0.05, a.pet.sleeping, false, None);
        ui::draw(&c, &a);
        c.png(&format!("{dir}/pet{i:03}.png"))
    }

    let c = draw::Canvas::new(574, 248);
    let mut m = motion::Motion::default();
    let mut x = 446.;
    for i in 0..240 {
        let t = (i % 120) as f64 / 30.;
        let speed = (if i < 120 { -1. } else { 1. }) * motion::beat(t, 0., 0.52, 3.1, 3.62);
        let dx = speed * 102. / 30.;
        x += dx;
        m.step(1. / 30., false, false, None);
        m.drive(1. / 30., speed * 102., 0., dx.abs());
        c.clear();
        kitten::cat(&c, x, 230., 1., &m, 1);
        c.png(&format!("{dir}/walk{i:03}.png"));
    }
}
