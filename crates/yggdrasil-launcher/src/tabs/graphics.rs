//! Grafik & Display Tab: Auflösung, Modus, UI-Scale, Anisotropes Filtering,
//! Kamera-Zoom, Effect Alpha, Screen Shake, VSync/FPS.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::Settings;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.heading("Grafik & Display");
    ui.add_space(10.0);

    egui::Grid::new("graphics_grid")
        .num_columns(2)
        .spacing([20.0, 10.0])
        .show(ui, |ui| {
            // Vollbild
            ui.label("Vollbild");
            ui.checkbox(&mut settings.display.fullscreen, "Aktiviert");
            ui.end_row();

            // Borderless Windowed
            ui.label("Borderless Windowed");
            ui.checkbox(&mut settings.display.borderless, "Rahmenloses Fenster");
            ui.end_row();

            // Auflösung
            ui.label("Auflösung");
            let res_text = format!("{} × {}", settings.display.width, settings.display.height);
            if ui.button(res_text).clicked() {
                // Auflösung auswählen (Placeholder für dynamische Monitor-Modi)
            }
            ui.end_row();

            // UI-Scale
            ui.label("UI-Scale (4K/WQHD)");
            egui::ComboBox::from_label("")
                .selected_text(&settings.display.ui_scale)
                .show_ui(ui, |ui| {
                    for scale in &["Auto", "1.0x", "1.25x", "1.5x", "1.75x", "2.0x"] {
                        ui.selectable_value(&mut settings.display.ui_scale, scale.to_string(), *scale);
                    }
                });
            ui.end_row();

            // 16x Anisotropic Filtering
            ui.label("Anisotropes Filtering (16x)");
            ui.checkbox(&mut settings.display.anisotropic, "Scharfe 3D-Texturen");
            ui.end_row();

            // Kamera-Zoom max
            ui.label("Kamera-Zoom max");
            ui.add(egui::DragValue::new(&mut settings.display.camera_max_distance).speed(10.0));
            ui.end_row();

            // Kamera-Smoothing
            ui.label("Kamera-Smoothing");
            ui.checkbox(&mut settings.display.camera_smoothing, "Sanfte Kamerabewegung");
            ui.end_row();

            // Effect Alpha
            ui.label("Effect Alpha (/effect_alpha)");
            ui.add(
                egui::DragValue::new(&mut settings.display.effect_alpha)
                    .speed(1.0)
                    .suffix("%"),
            );
            ui.end_row();

            // Screen Shake
            ui.label("Screen-Shake");
            ui.checkbox(&mut settings.display.screen_shake, "Bildschirm-Erschütterung");
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label("Diese Werte werden in yggdrasil_client.ini gespeichert und beim Start von Yggdrasil.exe eingelesen.");
    ui.label("Änderungen wirken sich auf den RO-Client aus (Patches 0002, 0003a, 0005, 0007).");
}
