// SPDX-License-Identifier: AGPL-3.0-only
//! The desktop program. It shows the screens in a window of the operating system.
//!
//! Use: `hyperhyperion-gui [CONFIGURATION]`. With a configuration file, the program starts this
//! machine immediately.

// Windows must not open a second window for text.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod computer;
mod recent;

use computer::Computer;
use eframe::egui::{IconData, Ui, ViewportBuilder};
use gui_screens::App;

/// The size of the program icon.
const ICON_SIZE: usize = 128;

/// The window.
struct Window(App);

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

fn main() -> eframe::Result {
    let side = ICON_SIZE as u32;
    let icon = IconData { rgba: gui_screens::icon_pixels(ICON_SIZE), width: side, height: side };
    let viewport = ViewportBuilder::default()
        .with_app_id("hyperhyperion")
        .with_icon(icon)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([760.0, 480.0]);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "HyperHyperion",
        options,
        Box::new(|creation| {
            let mut app = App::new(&creation.egui_ctx, Computer::new());
            if let Some(configuration) = std::env::args().nth(1) {
                app.start(&creation.egui_ctx, &configuration);
            }
            Ok(Box::new(Window(app)))
        }),
    )
}
