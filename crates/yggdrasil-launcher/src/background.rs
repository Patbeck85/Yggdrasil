//! Hintergrundbild-Handling: lädt `launcher_bg.png` als egui-Textur.
//! Falls die Datei fehlt, wird auf Gradient-Fallback zurückgegriffen.
//! Kein unsafe / unwrap / expect / panic.

use egui::{ColorImage, TextureHandle, TextureOptions};
use std::path::Path;

/// Lädt `launcher_bg.png` aus dem angegebenen Pfad.
/// Gibt `Some(TextureHandle)` bei Erfolg, `None` wenn Datei fehlt oder nicht ladbar ist.
pub fn load_background_texture(ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
    if !path.exists() {
        return None;
    }

    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return None,
    };

    let image = match image::load_from_memory(&bytes) {
        Ok(img) => img,
        Err(_) => return None,
    };

    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let pixels: Vec<u8> = rgba.into_raw();

    let color_image = ColorImage::from_rgba_unmultiplied(size, &pixels);

    Some(ctx.load_texture("launcher_bg", color_image, TextureOptions::default()))
}

/// Pfad zur Hintergrundbild-Datei (neben der EXE)
pub fn background_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.join("launcher_bg.png");
        }
    }
    std::path::PathBuf::from("launcher_bg.png")
}
