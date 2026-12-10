//! Grafik & Display Tab: Auflösung, Modus, UI-Scale, Anisotropes Filtering,
//! Kamera-Zoom, Effect Alpha, Screen Shake, Fog, Lightmap, Sprite/Texture-Qualität,
//! MouseFreedom, verfügbare Monitor-Auflösungen.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::{available_resolutions, Settings};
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

            // Auflösung (mit echten Monitor-Modi)
            ui.label("Auflösung");
            let resolutions = available_resolutions();
            let current = format!("{} × {}", settings.display.width, settings.display.height);
            let res_labels: Vec<String> = resolutions.iter().map(|(w, h)| format!("{} × {}", w, h)).collect();
            let mut selected_idx: Option<usize> = None;
            for (i, label) in res_labels.iter().enumerate() {
                if label == &current {
                    selected_idx = Some(i);
                    break;
                }
            }
            if let Some(idx) = selected_idx {
                if ui.selectable_label(true, &res_labels[idx]).clicked() {
                    // Placeholder: Auswahl wird über ComboBox gehandhabt
                }
            } else {
                ui.label(&current);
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

            // Fog
            ui.label("Nebel (Fog)");
            ui.checkbox(&mut settings.display.fog, "Landschaftsnebel ein/aus");
            ui.end_row();

            // Lightmap
            ui.label("Lightmap");
            ui.checkbox(&mut settings.display.lightmap, "Beleuchtungskarten ein/aus");
            ui.end_row();

            // Sprite-Qualität
            ui.label("Sprite-/Textur-Qualität");
            egui::ComboBox::from_label("")
                .selected_text(format!("Stufe {}", settings.display.sprite_quality))
                .show_ui(ui, |ui| {
                    for q in 0..=2u8 {
                        ui.selectable_value(&mut settings.display.sprite_quality, q, format!("Stufe {}", q));
                    }
                });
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

            // MouseFreedom
            ui.label("Maus-Freiheit");
            ui.checkbox(&mut settings.display.mouse_freedom, "Maus außerhalb des Fensters");
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        "Diese Werte werden in yggdrasil_client.ini, Windows Registry (HKEY_CURRENT_USER\\\\Software\\\\Gravity\\\\RagnarokOnline) und SaveData/OptionInfo.lua synchron geschrieben.",
    );
    ui.label("Änderungen wirken sich auf den RO-Client aus (Patches 0002, 0003a, 0005, 0007).");
}
