//! Yggdrasil-Launcher — Modern RO Launcher (egui/eframe, 60 FPS particle background)
//! Zero unsafe / unwrap / expect / panic in production code.
//! clippy::float_arithmetic ist hier erlaubt, da egui-UI-Koordinaten f32 verwenden.
#![allow(clippy::float_arithmetic)]

mod app;
mod background;
mod gradient;
mod particles;
mod settings;
mod tabs;

use eframe::egui;
use eframe::run_native;
use eframe::NativeOptions;

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([1024.0, 576.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(),
        ..Default::default()
    };
    run_native(
        "Yggdrasil Launcher",
        options,
        Box::new(|_cc| Box::<crate::app::MainApp>::default()),
    )
}

impl Default for crate::app::MainApp {
    fn default() -> Self {
        Self::new()
    }
}
