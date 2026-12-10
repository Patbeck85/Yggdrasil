//! Gameplay & QoL Tab: Kamera-Zoom, Screen-Shake, Effect-Alpha, Live-Ping/FPS-HUD,
//! Skill-Input-Queue, Multiclient, Aura-Level.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::Settings;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.heading("Gameplay & Yggdrasil-QoL");
    ui.add_space(10.0);

    egui::Grid::new("gameplay_grid")
        .num_columns(2)
        .spacing([20.0, 10.0])
        .show(ui, |ui| {
            // Erweiterter Kamera-Zoom
            ui.label("Erweiterter Kamera-Zoom & Pitch");
            ui.checkbox(&mut settings.gameplay.extended_zoom, "bis 1800 Distanz");
            ui.end_row();

            // Screen-Shake
            ui.label("Screen-Shake");
            ui.checkbox(&mut settings.gameplay.screen_shake, "AN / AUS");
            ui.end_row();

            // Effect-Alpha
            ui.label("Effect-Alpha (10–100%)");
            ui.add(
                egui::DragValue::new(&mut settings.gameplay.effect_alpha)
                    .speed(1.0)
                    .suffix("%"),
            );
            ui.end_row();

            // Live-Ping & FPS HUD
            ui.label("Live-Ping & FPS HUD");
            ui.checkbox(&mut settings.gameplay.live_ping_fps_hud, "AN / AUS");
            ui.end_row();

            // Skill-Input-Queue
            ui.label("Skill-Input-Queue (Smart Cast)");
            ui.checkbox(&mut settings.gameplay.skill_input_queue, "AN / AUS");
            ui.end_row();

            // Multiclient
            ui.label("Multiclient");
            ui.checkbox(&mut settings.gameplay.multiclient, "Mehrere Clients gleichzeitig");
            ui.end_row();

            // Aura-Level
            ui.label("Aura-Level");
            ui.add(egui::DragValue::new(&mut settings.gameplay.aura_level).speed(1.0));
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label("Diese Einstellungen entsprechen den RO-Client-Patches:");
    ui.label("• 0002: 4K UI-Scaling & erweiterter Zoom");
    ui.label("• 0003a: Borderless, Multiclient, Audio-Branding");
    ui.label("• 0007: Effect Alpha, Anisotropes Filtering, Kamera-Smoothing");
    ui.label("• 0009: Anti-Rubberband (Soft-Walk-Reconciliation)");
}
