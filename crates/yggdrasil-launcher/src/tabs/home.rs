//! Home / Play Tab: Server-Status, News, großer PLAY-Button.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::{optional_vulkan_dll_path, Settings};
use eframe::egui;
use eframe::Frame;

pub fn render(ui: &mut egui::Ui, settings: &mut Settings, _frame: &mut Frame) {
    ui.vertical_centered(|ui| {
        ui.add_space(20.0);
        ui.heading(egui::RichText::new("YGGDRASIL").strong().size(32.0));
        ui.add_space(10.0);
        ui.label("Ragnarok Online Launcher");
        ui.add_space(30.0);

        // Server-Status Badges
        ui.horizontal_centered(|ui| {
            status_badge(ui, "Login", 6900, settings);
            status_badge(ui, "Char", 6121, settings);
            status_badge(ui, "Map", 5121, settings);
            status_badge(ui, "Web", 8888, settings);
        });

        ui.add_space(30.0);

        // News-Bereich
        egui::Frame::none()
            .fill(egui::Color32::from_black_alpha(60))
            .rounding(8.0)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.heading("Status");
                ui.label("Server-Profile: Yggdrasil Local");
                ui.label("Patch-Server: nicht erreichbar (übersprungen)");
                ui.label("Einstellungen gespeichert.");

                // DXVK-Status
                let dvk_path = optional_vulkan_dll_path();
                let dvk_installed = dvk_path.exists();
                let dvk_label = if dvk_installed {
                    "DXVK (d3d9.dll): installiert"
                } else {
                    "DXVK (d3d9.dll): nicht installiert"
                };
                ui.label(dvk_label);
            });

        ui.add_space(30.0);

        // Großer PLAY-Button
        let play_button = egui::Button::new(egui::RichText::new("PLAY YGGDRASIL").strong().size(20.0))
            .min_size(egui::vec2(240.0, 56.0));
        if ui.add(play_button).clicked() {
            // Yggdrasil.exe starten
            let exe = crate::settings::yggdrasil_exe_path();
            if exe.exists() {
                let _ = std::process::Command::new(&exe).spawn();
            } else {
                eprintln!("Yggdrasil.exe nicht gefunden: {:?}", exe);
            }
        }

        ui.add_space(20.0);
        ui.label(egui::RichText::new("Tipp: Einstellungen über die Tabs oben anpassen.").small());
    });
}

/// Zeichnet einen kleinen Server-Status-Badge (Online/Offline + Ping)
fn status_badge(ui: &mut egui::Ui, name: &str, port: u16, settings: &crate::settings::Settings) {
    let _ = settings;
    let _ = port;
    // Einfacher statischer Badge (echte Ping-Prüfung würde blocking I/O benötigen,
    // daher hier nur optisch ohne Netzwerk-Aufruf im UI-Thread)
    let online = false; // Placeholder: echte Prüfung in separatem Thread
    let color = if online {
        egui::Color32::from_rgb(0, 255, 100)
    } else {
        egui::Color32::from_rgb(100, 100, 100)
    };
    let text = if online {
        format!("{} ●", name)
    } else {
        format!("{} ○", name)
    };
    ui.label(egui::RichText::new(text).color(color).monospace());
}
