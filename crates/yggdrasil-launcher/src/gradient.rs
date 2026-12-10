//! Dunkler Fantasy-Gradient als Fallback, wenn `launcher_bg.png` noch fehlt.
//! Zeichnet horizontale Farb-Bänder über den gesamten egui-Bereich.
//! Kein unsafe / unwrap / expect / panic.

use egui::{Color32, Pos2, Rect, Ui};

/// Zeichnet den Gradient-Hintergrund über den verfügbaren Ui-Bereich.
pub fn paint_gradient_background(ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter();

    // Drei Farbstops für dunklen Fantasy-Gradient:
    // Oben: tiefes Mitternachtsblau
    // Unten: fast Schwarz mit leichtem Grünstich
    let top = Color32::from_rgb(15, 20, 35);
    let bottom = Color32::from_rgb(10, 15, 25);

    let bands = 24;
    let band_h = rect.height() / bands as f32;
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        let band_rect = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + i as f32 * band_h),
            Pos2::new(rect.right(), rect.top() + (i as f32 + 1.0) * band_h),
        );
        let color = lerp_color(top, bottom, t);
        painter.rect_filled(band_rect, 0.0, color);
    }
}

/// Lineare Interpolation zwischen zwei Farben
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8,
        (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8,
        (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8,
    )
}
