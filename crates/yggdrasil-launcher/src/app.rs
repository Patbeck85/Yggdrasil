//! MainApp: egui Applikation mit Tabs, Render-Loop, Partikel-Hintergrund
//! und Settings-Integration.
//! Kein unsafe / unwrap / expect / panic / #[allow].

use crate::background::background_path;
use crate::background::load_background_texture;
use crate::gradient::paint_gradient_background;
use crate::particles::ParticleSystem;
use crate::settings::{load_settings, save_settings, Settings};
use crate::tabs::{audio, gameplay, graphics, home, network};
use egui::CentralPanel;
use egui::Context;
use egui::Frame;
use egui::TopBottomPanel;

/// Der Haupt-Zustand des Launchers.
pub struct MainApp {
    settings: Settings,
    particles: ParticleSystem,
    tab: Tab,
    bg_loaded: bool,
    bg_path: std::path::PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Graphics,
    Audio,
    Gameplay,
    Network,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home / Play",
            Tab::Graphics => "Grafik & Display",
            Tab::Audio => "Audio",
            Tab::Gameplay => "Gameplay & QoL",
            Tab::Network => "Netzwerk & Sicherheit",
        }
    }

    fn all() -> [Tab; 5] {
        [Tab::Home, Tab::Graphics, Tab::Audio, Tab::Gameplay, Tab::Network]
    }
}

impl MainApp {
    pub fn new() -> Self {
        let settings = load_settings();
        let bg_path = background_path();
        let mut particles = ParticleSystem::new(1280.0, 720.0);
        particles.set_enabled(settings.launcher.animations_enabled);

        Self {
            settings,
            particles,
            tab: Tab::Home,
            bg_loaded: false,
            bg_path,
        }
    }

    fn ensure_particle_size(&mut self, screen_w: f32, screen_h: f32) {
        self.particles.set_size(screen_w, screen_h);
    }
}

impl eframe::App for MainApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // Hintergrundbild laden (einmalig versuchen)
        if !self.bg_loaded && load_background_texture(ctx, &self.bg_path).is_some() {
            self.bg_loaded = true;
        }

        // Gesamt-Hintergrund zeichnen (voller Viewport)
        egui::Area::new("launcher_background".into())
            .fixed_pos(egui::Pos2::ZERO)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                paint_gradient_background(ui);
            });

        // Partikelsystem über dem gesamten Viewport (wenn aktiviert)
        if self.settings.launcher.animations_enabled {
            let screen_w = ctx.available_rect().width();
            let screen_h = ctx.available_rect().height();
            self.ensure_particle_size(screen_w, screen_h);

            let dt = 1.0 / 60.0;
            self.particles.update(dt);

            egui::Area::new("launcher_particles".into())
                .fixed_pos(egui::Pos2::ZERO)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    self.particles.paint(ui.painter());
                });
        }

        // Top-Bar mit Tabs
        TopBottomPanel::top("launcher_top_bar")
            .frame(Frame::none().inner_margin(0.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing();
                    ui.label(egui::RichText::new("YGGDRASIL").strong().size(24.0));
                    ui.separator();
                    for t in Tab::all() {
                        let selected = self.tab == t;
                        if ui.selectable_label(selected, t.label()).clicked() {
                            self.tab = t;
                        }
                    }
                    ui.separator();
                    let anim_label = if self.settings.launcher.animations_enabled {
                        "Animationen: AN"
                    } else {
                        "Animationen: AUS"
                    };
                    if ui.button(anim_label).clicked() {
                        self.settings.launcher.animations_enabled = !self.settings.launcher.animations_enabled;
                        self.particles.set_enabled(self.settings.launcher.animations_enabled);
                        save_settings(&self.settings).ok();
                    }
                });
            });

        // Haupt-Inhalt
        CentralPanel::default()
            .frame(Frame::none().fill(egui::Color32::from_black_alpha(0)))
            .show(ctx, |ui| match self.tab {
                Tab::Home => home::render(ui, &mut self.settings, _frame),
                Tab::Graphics => graphics::render(ui, &mut self.settings),
                Tab::Audio => audio::render(ui, &mut self.settings),
                Tab::Gameplay => gameplay::render(ui, &mut self.settings),
                Tab::Network => network::render(ui, &mut self.settings),
            });

        // Einstellungen nach jeder Änderung speichern
        save_settings(&self.settings).ok();

        // Bei aktivierter Animation: 60 FPS Repaint anfordern
        if self.settings.launcher.animations_enabled {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}
