#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod ansi;
mod app;
mod file_dialog;
use serial_monitor::{filter, line_buffer};
mod logger;
mod serial_worker;
mod settings;
mod ui;

fn main() -> eframe::Result {
    eframe::run_native(
        "Serial Monitor",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::Monitor::new(cc)))),
    )
}
