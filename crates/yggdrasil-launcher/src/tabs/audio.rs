//! Audio Tab: Sound ON/OFF, BGM ON/OFF, Lautstärke-Regler.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::Settings;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.heading("Audio");
    ui.add_space(10.0);

    egui::Grid::new("audio_grid")
        .num_columns(2)
        .spacing([20.0, 10.0])
        .show(ui, |ui| {
            // Sound ON/OFF
            ui.label("Sound-Effekte");
            ui.checkbox(&mut settings.audio.sound_on, "Ein/Aus");
            ui.end_row();

            // Sound Volume
            ui.label("Sound-Lautstärke");
            ui.add(egui::Slider::new(&mut settings.audio.sound_volume, 0..=100).text("0–100"));
            ui.end_row();

            // BGM ON/OFF
            ui.label("Hintergrundmusik (BGM)");
            ui.checkbox(&mut settings.audio.bgm_on, "Ein/Aus");
            ui.end_row();

            // BGM Volume
            ui.label("BGM-Lautstärke");
            ui.add(egui::Slider::new(&mut settings.audio.bgm_volume, 0..=100).text("0–100"));
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label("Audio-Hotplug-Safe: Änderungen werden live übernommen.");
    ui.label("Erfordert Mss32.dll (Miles Sound System) neben Yggdrasil.exe.");
}
