//! Netzwerk & Sicherheit Tab: Server-Profil, TLS, Patch-Server-URL.
//! Kein unsafe / unwrap / expect / panic.

use crate::settings::Settings;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.heading("Netzwerk & Sicherheit");
    ui.add_space(10.0);

    egui::Grid::new("network_grid")
        .num_columns(2)
        .spacing([20.0, 10.0])
        .show(ui, |ui| {
            // Server IP
            ui.label("Server IP");
            ui.text_edit_singleline(&mut settings.network.server_ip);
            ui.end_row();

            // Server Port
            ui.label("Login-Port");
            ui.add(egui::DragValue::new(&mut settings.network.server_port).speed(1.0));
            ui.end_row();

            // Web Port
            ui.label("Web-Port (8888)");
            ui.add(egui::DragValue::new(&mut settings.network.web_port).speed(1.0));
            ui.end_row();

            // TLS 1.3
            ui.label("TLS 1.3 (<tls>)");
            ui.checkbox(&mut settings.network.tls, "Aktivieren (Dev: Self-Signed Opt-In)");
            ui.end_row();

            // Patch-Server URL
            ui.label("Patch-Server-URL");
            ui.text_edit_singleline(&mut settings.network.patch_url);
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);

    // clientinfo.xml Hinweis
    egui::Frame::none()
        .fill(egui::Color32::from_black_alpha(40))
        .rounding(6.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.label("clientinfo.xml wird automatisch aktualisiert:");
            ui.label(format!(
                "  <server><name>Yggdrasil Local</name><address>{}</address><port>{}</port><web>{}</web></server>",
                settings.network.server_ip, settings.network.server_port, settings.network.web_port,
            ));
            ui.label(format!("  <tls>{}</tls>", if settings.network.tls { "1" } else { "0" }));
        });

    ui.add_space(12.0);
    ui.label("Die Einstellungen werden in yggdrasil_client.ini und clientinfo.xml geschrieben.");
    ui.label("Yggdrasil.exe liest diese Dateien beim Start direkt ein.");
}
