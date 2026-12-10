//! Partikelsystem für den Yggdrasil-Launcher-Hintergrund.
//! Animierte Yggdrasil-Blätter (Smaragdgrün & Gold) + goldene Lichtfunken.
//! Sanfte Sinus-Windkurve, leichte Rotation, Parallax-Tiefe.
//! Abschaltbar über `animations_enabled` (Energiespar-Laptops).
//! Kein unsafe / unwrap / expect / panic.

use egui::{Color32, Pos2};

// ---------------------------------------------------------------------------
// Konstanten
// ---------------------------------------------------------------------------

const LEAF_COUNT: usize = 40;
const SPARK_COUNT: usize = 30;
const WIND_SPEED: f32 = 0.15;
const WIND_AMPLITUDE: f32 = 20.0;
const FALL_SPEED_BASE: f32 = 0.8;
const SPAWN_Y_OFFSET: f32 = 50.0;

// ---------------------------------------------------------------------------
// Partikel-Typen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum ParticleType {
    Leaf,
    Spark,
}

#[derive(Debug, Clone, Copy)]
struct LeafParams {
    _kind: ParticleType,
    /// Startposition X (0..1 des Bildschirmbreite)
    _start_x: f32,
    /// Startposition Y (0..1 des Bildschirmhöhe)
    _start_y: f32,
    /// Größe (0.5 = klein, 1.0 = mittel, 1.5 = groß)
    size: f32,
    /// Tiefenebene (0.0 = nah, 1.0 = weit weg für Parallax)
    depth: f32,
    /// Farbe (Smaragdgrün oder Gold)
    color: Color32,
    /// Alpha-Transparenz (0.0 .. 1.0)
    alpha: f32,
    /// Sinus-Phase für Wind
    wind_phase: f32,
    /// Aktuelle Rotation (Bogenmaß)
    rotation: f32,
    /// Rotationsgeschwindigkeit
    rotation_speed: f32,
    /// Fallgeschwindigkeit (pro Frame, skaliert mit depth)
    fall_speed: f32,
    /// Diagonale Drift-Richtung (-1.0 = links, 1.0 = rechts)
    drift: f32,
}

/// Ein lebender Partikel mit mutablem Zustand
#[derive(Debug, Clone)]
struct Particle {
    params: LeafParams,
    /// Aktuelle X-Position (in Pixeln)
    x: f32,
    /// Aktuelle Y-Position (in Pixeln)
    y: f32,
    /// Zeit seit Erstellung (in Sekunden, für Sinus-Wind)
    age: f32,
    /// Aktiv?
    active: bool,
}

impl Particle {
    fn new(params: LeafParams, screen_w: f32, screen_h: f32) -> Self {
        let x = params._start_x * screen_w;
        let y = params._start_y * screen_h;
        Self {
            params,
            x,
            y,
            age: 0.0,
            active: true,
        }
    }

    /// Berechnet die aktuelle Position basierend auf Alter, Wind und Fall
    fn update(&mut self, dt: f32, screen_w: f32, screen_h: f32) {
        if !self.active {
            return;
        }

        self.age += dt;

        // Sinus-Wind: horizontale Verschiebung über die Zeit
        let wind = (self.age * WIND_SPEED + self.params.wind_phase).sin() * WIND_AMPLITUDE;
        let drift_move = self.params.drift * dt * 15.0;

        // X bewegt sich: Wind + Drift + Parallax (tiefer = langsamer)
        let parallax_factor = 1.0 - self.params.depth * 0.5;
        self.x += (wind * dt * 0.5 + drift_move) * parallax_factor;

        // Y fällt: schneller für nahere Partikel (geringere depth)
        let fall = self.params.fall_speed * dt * (1.0 + (1.0 - self.params.depth));
        self.y += fall;

        // Rotation
        self.params.rotation += self.params.rotation_speed * dt * parallax_factor;

        // Reset wenn aus dem Bildlauf (unten oder weit rechts)
        if self.y > screen_h + SPAWN_Y_OFFSET {
            self.y = -SPAWN_Y_OFFSET;
            self.x = (self.x % screen_w).max(0.0);
            self.age = 0.0;
        }
        if self.x > screen_w + 100.0 {
            self.x = -50.0;
        }
        if self.x < -100.0 {
            self.x = screen_w + 50.0;
        }
    }

    /// Zeichnet den Partikel als einfaches Blatt (drehendes Viereck mit Spitze)
    fn paint(&self, painter: &egui::Painter, _screen_w: f32, _screen_h: f32) {
        if !self.active {
            return;
        }

        let center = Pos2::new(self.x, self.y);

        // Blatt-Form: dreieckig, leicht verlängert
        let half_w = 6.0 * self.params.size * (1.0 + 0.5 * (1.0 - self.params.depth));
        let half_h = 10.0 * self.params.size * (1.0 + 0.5 * (1.0 - self.params.depth));

        // Rotierte Eckpunkte
        let cos = self.params.rotation.cos();
        let sin = self.params.rotation.sin();

        let points = [
            Pos2::new(
                center.x - cos * half_w + sin * half_h,
                center.y - sin * half_w - cos * half_h,
            ),
            Pos2::new(
                center.x + cos * half_w + sin * half_h,
                center.y + sin * half_w - cos * half_h,
            ),
            Pos2::new(
                center.x + cos * half_w - sin * half_h,
                center.y + sin * half_w + cos * half_h,
            ),
            Pos2::new(
                center.x - cos * half_w - sin * half_h,
                center.y - sin * half_w + cos * half_h,
            ),
        ];

        let color = self.params.color.gamma_multiply(self.params.alpha);
        painter.add(egui::Shape::convex_polygon(
            points.to_vec(),
            color,
            egui::Stroke::new(1.0_f32, color),
        ));
    }
}

// ---------------------------------------------------------------------------
// Partikel-System
// ---------------------------------------------------------------------------

pub struct ParticleSystem {
    particles: Vec<Particle>,
    screen_w: f32,
    screen_h: f32,
    enabled: bool,
    time: f32,
}

impl ParticleSystem {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        let mut particles = Vec::with_capacity(LEAF_COUNT + SPARK_COUNT);

        // Blätter erstellen
        for i in 0..LEAF_COUNT {
            let params = Self::leaf_params(i, screen_w, screen_h);
            particles.push(Particle::new(params, screen_w, screen_h));
        }

        // Lichtfunken erstellen
        for i in 0..SPARK_COUNT {
            let params = Self::spark_params(i, screen_w, screen_h);
            particles.push(Particle::new(params, screen_w, screen_h));
        }

        Self {
            particles,
            screen_w,
            screen_h,
            enabled: true,
            time: 0.0,
        }
    }

    fn leaf_params(index: usize, _screen_w: f32, _screen_h: f32) -> LeafParams {
        let i = index as f32;
        let is_gold = i % 3.0 == 0.0; // jedes dritte Blatt ist Gold
        let color = if is_gold {
            Color32::from_rgb(255, 215, 0) // Gold
        } else {
            Color32::from_rgb(46, 139, 87) // Smaragdgrün (SeaGreen)
        };

        let size = 0.6 + (i as usize % 5) as f32 * 0.2; // 0.6 .. 1.4
        let depth = (i as usize % 4) as f32 / 3.0; // 0.0 .. 1.0 (Parallax-Ebenen)
        let alpha = 0.4 + (i as usize % 7) as f32 * 0.1; // 0.4 .. 1.0
        let wind_phase = i * 0.7;
        let rotation = (i * 0.3).sin();
        let rotation_speed = 0.3 + (i as usize % 3) as f32 * 0.2;
        let fall_speed = FALL_SPEED_BASE * (0.5 + depth * 0.5);
        let drift = if (i as usize).is_multiple_of(2) { 1.0 } else { -1.0 };

        let _start_x = (i * 37.0).sin() * 0.5 + 0.5; // 0.0 .. 1.0
        let _start_y = (i * 13.0).sin() * 0.5 + 0.5; // 0.0 .. 1.0

        LeafParams {
            _kind: ParticleType::Leaf,
            _start_x,
            _start_y,
            size,
            depth,
            color,
            alpha,
            wind_phase,
            rotation,
            rotation_speed,
            fall_speed,
            drift,
        }
    }

    fn spark_params(index: usize, _screen_w: f32, _screen_h: f32) -> LeafParams {
        let i = index as f32;
        let color = Color32::from_rgb(255, 220, 120); // Goldenes Licht

        let size = 0.3 + (i as usize % 4) as f32 * 0.15; // kleine Funken
        let depth = 0.2 + (i as usize % 5) as f32 * 0.2; // eher weit weg (subtil)
        let alpha = 0.3 + (i as usize % 6) as f32 * 0.15;
        let wind_phase = i * 1.1;
        let rotation = 0.0;
        let rotation_speed = 0.0; // Funken drehen nicht
        let fall_speed = FALL_SPEED_BASE * 0.3; // langsamere Fallung
        let drift = if (i as usize).is_multiple_of(2) { 0.5 } else { -0.5 };

        let _start_x = (i * 53.0).sin() * 0.5 + 0.5;
        let _start_y = (i * 21.0).sin() * 0.5 + 0.5;

        LeafParams {
            _kind: ParticleType::Spark,
            _start_x,
            _start_y,
            size,
            depth,
            color,
            alpha,
            wind_phase,
            rotation,
            rotation_speed,
            fall_speed,
            drift,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_size(&mut self, w: f32, h: f32) {
        self.screen_w = w;
        self.screen_h = h;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        if !self.enabled {
            return;
        }
        for p in &mut self.particles {
            p.update(dt, self.screen_w, self.screen_h);
        }
    }

    pub fn paint(&self, painter: &egui::Painter) {
        if !self.enabled {
            return;
        }
        for p in &self.particles {
            p.paint(painter, self.screen_w, self.screen_h);
        }
    }
}

// Einheitstests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_system_creates_expected_count() {
        let sys = ParticleSystem::new(800.0, 600.0);
        assert_eq!(sys.particles.len(), LEAF_COUNT + SPARK_COUNT);
    }

    #[test]
    fn update_does_not_panic() {
        let mut sys = ParticleSystem::new(800.0, 600.0);
        sys.update(0.016);
        sys.update(0.016);
        // Alle Partikel sollten noch aktiv sein (oder resetet)
        for p in &sys.particles {
            assert!(p.active || p.x.is_finite());
        }
    }

    #[test]
    fn disabled_system_still_has_particles() {
        let mut sys = ParticleSystem::new(800.0, 600.0);
        sys.set_enabled(false);
        sys.update(0.016);
        assert_eq!(sys.particles.len(), LEAF_COUNT + SPARK_COUNT);
    }
}
