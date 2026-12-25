#![windows_subsystem = "windows"]

mod app;
mod color;
mod custom;
mod desk;
mod desktop;
mod display;
mod driver;
mod film;
mod lang;
mod logo;
mod menu;
mod nvapi;
mod pages;
mod programs;
mod scene;
mod settings;
mod signal;
mod sizes;
mod ui;
mod video;

use eframe::egui;

fn apply_color() -> std::io::Result<()> {
    let mut last = Ok(());
    for _ in 0..3 {
        std::thread::sleep(std::time::Duration::from_secs(4));
        last = color::apply_saved().map_err(|e| std::io::Error::other(e.to_string()));
        if last.is_ok() {
            break;
        }
    }
    last
}

fn main() -> eframe::Result {
    lang::load();
    let done = |r: std::io::Result<()>| match r {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            println!("{e}");
            std::process::exit(1)
        }
    };
    match std::env::args().nth(1).as_deref() {
        Some("--apply-color") => done(apply_color()),
        Some("--install-menu") => done(menu::install()),
        Some("--uninstall-menu") => done(menu::uninstall()),
        _ => {}
    }
    let size = menu::ICON as u32;
    let icon = egui::IconData { rgba: menu::icon_rgba(), width: size, height: size };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 860.0])
            .with_min_inner_size([1000.0, 660.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("NvPanel", options, Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))))
}
