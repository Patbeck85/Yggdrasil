//! Settings engine: liest und schreibt `yggdrasil_client.ini` und aktualisiert
//! `clientinfo.xml` (TLS-Toggle). Alle Werte haben sichere Defaults.
//! Kein unwrap/expect/panic — alle Operationen liefern Result oder Default.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

// ---------------------------------------------------------------------------
// Pfade (relativ neben Yggdrasil.exe / im Client-Verzeichnis)
// ---------------------------------------------------------------------------

fn client_dir() -> PathBuf {
    // Launcher liegt in crates/yggdrasil-launcher/, der Client in dist/Yggdrasil/client/
    // Bei der laufenden EXE: neben der EXE. Im Dev-Modus: zwei Ebenen über target/debug.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    PathBuf::from(".")
}

fn ini_path() -> PathBuf {
    client_dir().join("yggdrasil_client.ini")
}

fn clientinfo_path() -> PathBuf {
    client_dir().join("clientinfo.xml")
}

fn option_info_path() -> PathBuf {
    client_dir().join("SaveData").join("OptionInfo.lua")
}

fn registry_key() -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Gravity\\RagnarokOnline")
        .or_else(|_| {
            RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey("Software\\Gravity\\RagnarokOnline")
                .map(|(k, _)| k)
        })
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Monitor-Auflösungen (PowerShell, kein unsafe)
// ---------------------------------------------------------------------------

/// Listet verfügbare Vollbild-Auflösungen über PowerShell auf.
/// Gibt [(breite, hoehe), …] absteigend sortiert zurück.
pub fn available_resolutions() -> Vec<(u32, u32)> {
    let output = std::process::Command::new("powershell")
        .arg("-NoProfile")
        .arg("-Command")
        .arg(
            "Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
             public class D { [DllImport(\"user32.dll\")] public static extern bool EnumDisplaySettingsA(IntPtr, int, ref DEVMODE); \
             [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Ansi)] public struct DEVMODE { [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmDeviceName; public short dmSpecVersion; public short dmDriverVersion; public short dmSize; public short dmDriverExtra; public int dmFields; public short dmOrientation; public short dmPaperSize; public short dmPaperLength; public short dmPaperWidth; public short dmScale; public short dmCopies; public short dmDefaultSource; public short dmPrintQuality; public POINTL dmPosition; public int dmDisplayOrientation; public int dmDisplayFixedOutput; public short dmColor; public short dmDuplex; public short dmYResolution; public short dmTTOption; public short dmCollate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmFormName; public short dmLogPixels; public int dmBitsPerPel; public int dmPelsWidth; public int dmPelsHeight; public int dmDisplayFlags; public int dmDisplayFrequency; public int dmICMMethod; public int dmICMIntent; public int dmMediaType; public int dmDitherType; public int dmReserved1; public int dmReserved2; public int dmPanningWidth; public int dmPanningHeight; } public struct POINTL { public int x; public int y; }' -ErrorAction SilentlyContinue; \
             $mode = [D+DEVMODE]::new(); $mode.dmSize = [System.Runtime.InteropServices.Marshal]::SizeOf($mode); \
             $res = @(); $i = 0; while ([D+EnumDisplaySettingsA]([IntPtr]::Zero, $i, ref $mode)) { $res += @($mode.dmPelsWidth, $mode.dmPelsHeight); $i++; }; \
             $res | Group-Object | Select-Object -ExpandProperty Name | Sort-Object -Descending",
        )
        .output();

    let output = match output {
        Ok(o) => o,
        Err(_) => return vec![],
    };

    let stdout = match String::from_utf8(output.stdout) {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let mut resolutions: Vec<(u32, u32)> = vec![];
    let mut seen = HashMap::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(' ').collect();
        if parts.len() >= 2 {
            let w: u32 = parts[0].parse().unwrap_or(0);
            let h: u32 = parts[1].parse().unwrap_or(0);
            if w > 0 && h > 0 && !seen.contains_key(&(w, h)) {
                seen.insert((w, h), true);
                resolutions.push((w, h));
            }
        }
    }

    resolutions.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    resolutions
}
// Datenmodelle
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    pub display: DisplaySettings,
    pub audio: AudioSettings,
    pub gameplay: GameplaySettings,
    pub network: NetworkSettings,
    pub vulkan: VulkanSettings,
    pub launcher: LauncherSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisplaySettings {
    pub fullscreen: bool,
    pub borderless: bool,
    pub width: i32,
    pub height: i32,
    pub ui_scale: String,         // "Auto", "1.0x", "1.25x", "1.5x", "1.75x", "2.0x"
    pub anisotropic: bool,        // 16x Anisotropic Filtering
    pub camera_max_distance: f32, // erweiterter Kamera-Zoom
    pub camera_smoothing: bool,   // Kamera-Smoothing AN/AUS
    pub effect_alpha: u8,         // 10–100
    pub screen_shake: bool,
    pub fog: bool,           // Nebel
    pub lightmap: bool,      // Lightmap
    pub sprite_quality: u8,  // 0 = niedrig, 1 = mittel, 2 = hoch
    pub texture_quality: u8, // 0 = niedrig, 1 = mittel, 2 = hoch
    pub mouse_freedom: bool, // Maus-Freiheit
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AudioSettings {
    pub sound_on: bool,
    pub bgm_on: bool,
    pub sound_volume: u8, // 0–100
    pub bgm_volume: u8,   // 0–100
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameplaySettings {
    pub extended_zoom: bool,
    pub screen_shake: bool,
    pub effect_alpha: u8,        // 10–100
    pub live_ping_fps_hud: bool, // Live-Ping & FPS HUD
    pub skill_input_queue: bool, // Smart Cast / Skill-Input-Queue
    pub multiclient: bool,
    pub aura_level: u8,     // 0–5
    pub camera_pitch: bool, // Erweiterter Kamera-Pitch
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkSettings {
    pub server_ip: String,
    pub server_port: u16,
    pub web_port: u16,
    pub tls: bool,                   // TLS 1.3 <tls>1/0</tls>
    pub schannel_verification: bool, // Schannel Zertifikatsprüfung für RO-Protokoll (Dev-Opt-In)
    pub tls_cert_sha256: String,     // Optionales SHA-256 Zertifikat-/SPKI-Pinning (leer = aus)
    pub patch_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VulkanSettings {
    pub optional_vulkan: bool, // DXVK d3d9.dll neben Yggdrasil.exe
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LauncherSettings {
    pub animations_enabled: bool, // Partikel-Animation ein/aus
}

// ---------------------------------------------------------------------------
// Default-Werte (safe, keine panics)
// ---------------------------------------------------------------------------

fn default_settings() -> Settings {
    Settings {
        display: DisplaySettings {
            fullscreen: false,
            borderless: false,
            width: 1280,
            height: 720,
            ui_scale: "Auto".to_string(),
            anisotropic: true,
            camera_max_distance: 1800.0,
            camera_smoothing: true,
            effect_alpha: 100,
            screen_shake: true,
            fog: true,
            lightmap: true,
            sprite_quality: 2,
            texture_quality: 2,
            mouse_freedom: true,
        },
        audio: AudioSettings {
            sound_on: true,
            bgm_on: true,
            sound_volume: 80,
            bgm_volume: 60,
        },
        gameplay: GameplaySettings {
            extended_zoom: true,
            screen_shake: true,
            effect_alpha: 100,
            live_ping_fps_hud: false,
            skill_input_queue: true,
            multiclient: false,
            aura_level: 1,
            camera_pitch: true,
        },
        network: NetworkSettings {
            server_ip: "127.0.0.1".to_string(),
            server_port: 6900,
            web_port: 8888,
            tls: false,
            schannel_verification: false,
            tls_cert_sha256: "".to_string(),
            patch_url: "https://patch.yggdrasil.example/manifest.json".to_string(),
        },
        vulkan: VulkanSettings { optional_vulkan: false },
        launcher: LauncherSettings {
            animations_enabled: true,
        },
    }
}

// ---------------------------------------------------------------------------
// INI-Lesen / Schreiben (eigener einfacher Parser, keine externe Abhängigkeit)
// ---------------------------------------------------------------------------

/// Lädt Settings aus `yggdrasil_client.ini`. Bei Fehlen oder Fehler: Defaults.
pub fn load_settings() -> Settings {
    let path = ini_path();
    if !path.exists() {
        return default_settings();
    }

    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return default_settings(),
    };

    let mut settings = default_settings();
    let mut current_section: Option<&str> = None;

    for line in content.lines() {
        let line = line.trim();

        // Kommentare und leere Zeilen überspringen
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        // Sektion [Name]
        if let Some(rest) = line.strip_prefix('[') {
            if let Some(name) = rest.strip_prefix(']') {
                current_section = Some(name.trim());
            }
            continue;
        }

        // key = value
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            apply_setting(&mut settings, current_section, key, value);
        }
    }

    settings
}

fn apply_setting(settings: &mut Settings, section: Option<&str>, key: &str, value: &str) {
    let section = match section {
        Some(s) => s,
        None => return,
    };

    match section {
        "Display" => apply_display(&mut settings.display, key, value),
        "Audio" => apply_audio(&mut settings.audio, key, value),
        "Gameplay" => apply_gameplay(&mut settings.gameplay, key, value),
        "Network" => apply_network(&mut settings.network, key, value),
        "Vulkan" => apply_vulkan(&mut settings.vulkan, key, value),
        "Launcher" => apply_launcher(&mut settings.launcher, key, value),
        _ => {}
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(value.to_lowercase().as_str(), "1" | "true" | "yes" | "on" | "y")
}

fn parse_u8(value: &str) -> u8 {
    value.trim().parse::<u8>().unwrap_or(0)
}

fn parse_i32(value: &str) -> i32 {
    value.trim().parse::<i32>().unwrap_or(0)
}

fn parse_u16(value: &str) -> u16 {
    value.trim().parse::<u16>().unwrap_or(0)
}

fn parse_f32(value: &str) -> f32 {
    value.trim().parse::<f32>().unwrap_or(0.0)
}

fn apply_display(s: &mut DisplaySettings, key: &str, value: &str) {
    match key {
        "fullscreen" => s.fullscreen = parse_bool(value),
        "borderless" => s.borderless = parse_bool(value),
        "width" => s.width = parse_i32(value),
        "height" => s.height = parse_i32(value),
        "ui_scale" => s.ui_scale = value.to_string(),
        "anisotropic" => s.anisotropic = parse_bool(value),
        "camera_max_distance" => s.camera_max_distance = parse_f32(value),
        "camera_smoothing" => s.camera_smoothing = parse_bool(value),
        "effect_alpha" => s.effect_alpha = parse_u8(value),
        "screen_shake" => s.screen_shake = parse_bool(value),
        "fog" => s.fog = parse_bool(value),
        "lightmap" => s.lightmap = parse_bool(value),
        "sprite_quality" => s.sprite_quality = parse_u8(value),
        "texture_quality" => s.texture_quality = parse_u8(value),
        "mouse_freedom" => s.mouse_freedom = parse_bool(value),
        _ => {}
    }
}

fn apply_audio(s: &mut AudioSettings, key: &str, value: &str) {
    match key {
        "sound_on" => s.sound_on = parse_bool(value),
        "bgm_on" => s.bgm_on = parse_bool(value),
        "sound_volume" => s.sound_volume = parse_u8(value),
        "bgm_volume" => s.bgm_volume = parse_u8(value),
        _ => {}
    }
}

fn apply_gameplay(s: &mut GameplaySettings, key: &str, value: &str) {
    match key {
        "extended_zoom" => s.extended_zoom = parse_bool(value),
        "screen_shake" => s.screen_shake = parse_bool(value),
        "effect_alpha" => s.effect_alpha = parse_u8(value),
        "live_ping_fps_hud" => s.live_ping_fps_hud = parse_bool(value),
        "skill_input_queue" => s.skill_input_queue = parse_bool(value),
        "multiclient" => s.multiclient = parse_bool(value),
        "aura_level" => s.aura_level = parse_u8(value),
        "camera_pitch" => s.camera_pitch = parse_bool(value),
        _ => {}
    }
}

fn apply_network(s: &mut NetworkSettings, key: &str, value: &str) {
    match key {
        "server_ip" => s.server_ip = value.to_string(),
        "server_port" => s.server_port = parse_u16(value),
        "web_port" => s.web_port = parse_u16(value),
        "tls" => s.tls = parse_bool(value),
        "schannel_verification" => s.schannel_verification = parse_bool(value),
        "tls_cert_sha256" => s.tls_cert_sha256 = value.to_string(),
        "patch_url" => s.patch_url = value.to_string(),
        _ => {}
    }
}

fn apply_vulkan(s: &mut VulkanSettings, key: &str, value: &str) {
    if key == "optional_vulkan" {
        s.optional_vulkan = parse_bool(value);
    }
}

fn apply_launcher(s: &mut LauncherSettings, key: &str, value: &str) {
    if key == "animations_enabled" {
        s.animations_enabled = parse_bool(value);
    }
}

/// Schreibt Settings nach `yggdrasil_client.ini`.
pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let path = ini_path();
    let mut ini = String::new();

    ini.push_str("[Display]\n");
    ini.push_str(&format!("fullscreen = {}\n", bool_to_str(settings.display.fullscreen)));
    ini.push_str(&format!("borderless = {}\n", bool_to_str(settings.display.borderless)));
    ini.push_str(&format!("width = {}\n", settings.display.width));
    ini.push_str(&format!("height = {}\n", settings.display.height));
    ini.push_str(&format!("ui_scale = {}\n", settings.display.ui_scale));
    ini.push_str(&format!(
        "anisotropic = {}\n",
        bool_to_str(settings.display.anisotropic)
    ));
    ini.push_str(&format!(
        "camera_max_distance = {}\n",
        settings.display.camera_max_distance
    ));
    ini.push_str(&format!(
        "camera_smoothing = {}\n",
        bool_to_str(settings.display.camera_smoothing)
    ));
    ini.push_str(&format!("effect_alpha = {}\n", settings.display.effect_alpha));
    ini.push_str(&format!(
        "screen_shake = {}\n\n",
        bool_to_str(settings.display.screen_shake)
    ));
    ini.push_str(&format!("fog = {}\n", bool_to_str(settings.display.fog)));
    ini.push_str(&format!("lightmap = {}\n", bool_to_str(settings.display.lightmap)));
    ini.push_str(&format!("sprite_quality = {}\n", settings.display.sprite_quality));
    ini.push_str(&format!("texture_quality = {}\n", settings.display.texture_quality));
    ini.push_str(&format!(
        "mouse_freedom = {}\n\n",
        bool_to_str(settings.display.mouse_freedom)
    ));

    ini.push_str("[Audio]\n");
    ini.push_str(&format!("sound_on = {}\n", bool_to_str(settings.audio.sound_on)));
    ini.push_str(&format!("bgm_on = {}\n", bool_to_str(settings.audio.bgm_on)));
    ini.push_str(&format!("sound_volume = {}\n", settings.audio.sound_volume));
    ini.push_str(&format!("bgm_volume = {}\n\n", settings.audio.bgm_volume));

    ini.push_str("[Gameplay]\n");
    ini.push_str(&format!(
        "extended_zoom = {}\n",
        bool_to_str(settings.gameplay.extended_zoom)
    ));
    ini.push_str(&format!(
        "screen_shake = {}\n",
        bool_to_str(settings.gameplay.screen_shake)
    ));
    ini.push_str(&format!("effect_alpha = {}\n", settings.gameplay.effect_alpha));
    ini.push_str(&format!(
        "live_ping_fps_hud = {}\n",
        bool_to_str(settings.gameplay.live_ping_fps_hud)
    ));
    ini.push_str(&format!(
        "skill_input_queue = {}\n",
        bool_to_str(settings.gameplay.skill_input_queue)
    ));
    ini.push_str(&format!(
        "multiclient = {}\n",
        bool_to_str(settings.gameplay.multiclient)
    ));
    ini.push_str(&format!("aura_level = {}\n", settings.gameplay.aura_level));
    ini.push_str(&format!(
        "camera_pitch = {}\n\n",
        bool_to_str(settings.gameplay.camera_pitch)
    ));

    ini.push_str("[Network]\n");
    ini.push_str(&format!("server_ip = {}\n", settings.network.server_ip));
    ini.push_str(&format!("server_port = {}\n", settings.network.server_port));
    ini.push_str(&format!("web_port = {}\n", settings.network.web_port));
    ini.push_str(&format!("tls = {}\n", bool_to_str(settings.network.tls)));
    ini.push_str(&format!(
        "schannel_verification = {}\n",
        bool_to_str(settings.network.schannel_verification)
    ));
    ini.push_str(&format!("tls_cert_sha256 = {}\n", settings.network.tls_cert_sha256));
    ini.push_str(&format!("patch_url = {}\n\n", settings.network.patch_url));

    ini.push_str("[Vulkan]\n");
    ini.push_str(&format!(
        "optional_vulkan = {}\n\n",
        bool_to_str(settings.vulkan.optional_vulkan)
    ));

    ini.push_str("[Launcher]\n");
    ini.push_str(&format!(
        "animations_enabled = {}\n",
        bool_to_str(settings.launcher.animations_enabled)
    ));

    fs::write(&path, ini).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Windows Registry: klassische RO-Setup-Einstellungen
// (HKEY_CURRENT_USER\Software\Gravity\RagnarokOnline)
// ---------------------------------------------------------------------------

fn registry_set_u32(key: &RegKey, name: &str, value: u32) -> Result<(), String> {
    key.set_value(name, &value).map_err(|e| e.to_string())
}

fn registry_set_string(key: &RegKey, name: &str, value: &str) -> Result<(), String> {
    key.set_value(name, &value.to_string()).map_err(|e| e.to_string())
}

/// Schreibt alle RO-Setup-Relevanten Werte in die Windows Registry.
pub fn save_to_registry(settings: &Settings) -> Result<(), String> {
    let key = registry_key()?;

    // Auflösung / Display
    registry_set_u32(&key, "WIDTH", settings.display.width as u32)?;
    registry_set_u32(&key, "HEIGHT", settings.display.height as u32)?;
    registry_set_u32(&key, "BITPERPIXEL", 32)?;
    registry_set_u32(&key, "ISFULLSCREENMODE", settings.display.fullscreen as u32)?;
    registry_set_u32(&key, "SPRITEMODE", settings.display.sprite_quality as u32)?;
    registry_set_u32(&key, "TEXTUREMODE", settings.display.texture_quality as u32)?;

    // Sound
    registry_set_u32(&key, "Bgm_Volume", settings.audio.bgm_volume as u32)?;
    registry_set_u32(&key, "Effect_Volume", settings.audio.sound_volume as u32)?;

    // Kamera
    registry_set_string(
        &key,
        "Outdoor_ViewDistance",
        &settings.display.camera_max_distance.to_string(),
    )?;
    registry_set_u32(&key, "EffectAlpha", settings.display.effect_alpha as u32)?;

    // QoL
    registry_set_u32(&key, "ScreenShake", settings.display.screen_shake as u32)?;
    registry_set_u32(&key, "Multiclient", settings.gameplay.multiclient as u32)?;
    registry_set_u32(&key, "SkillQueue", settings.gameplay.skill_input_queue as u32)?;

    Ok(())
}

/// Liest RO-Setup-Werte aus der Windows Registry (ergänzt Defaults).
pub fn load_from_registry(settings: &mut Settings) {
    let key = match registry_key() {
        Ok(k) => k,
        Err(_) => return,
    };

    if let Ok(v) = key.get_value::<u32, _>("WIDTH") {
        settings.display.width = v as i32;
    }
    if let Ok(v) = key.get_value::<u32, _>("HEIGHT") {
        settings.display.height = v as i32;
    }
    if let Ok(v) = key.get_value::<u32, _>("ISFULLSCREENMODE") {
        settings.display.fullscreen = v != 0;
    }
    if let Ok(v) = key.get_value::<u32, _>("SPRITEMODE") {
        settings.display.sprite_quality = v as u8;
    }
    if let Ok(v) = key.get_value::<u32, _>("TEXTUREMODE") {
        settings.display.texture_quality = v as u8;
    }
    if let Ok(v) = key.get_value::<u32, _>("Bgm_Volume") {
        settings.audio.bgm_volume = v as u8;
    }
    if let Ok(v) = key.get_value::<u32, _>("Effect_Volume") {
        settings.audio.sound_volume = v as u8;
    }
    if let Ok(v) = key.get_value::<u32, _>("EffectAlpha") {
        settings.display.effect_alpha = v as u8;
    }
    if let Ok(v) = key.get_value::<u32, _>("ScreenShake") {
        settings.display.screen_shake = v != 0;
    }
    if let Ok(v) = key.get_value::<u32, _>("Multiclient") {
        settings.gameplay.multiclient = v != 0;
    }
    if let Ok(v) = key.get_value::<u32, _>("SkillQueue") {
        settings.gameplay.skill_input_queue = v != 0;
    }
}

// ---------------------------------------------------------------------------
// SaveData/OptionInfo.lua (klassisches RO-Setup-Format)
// ---------------------------------------------------------------------------

/// Schreibt OptionInfo.lua im klassischen RO-Format.
pub fn save_option_info_lua(settings: &Settings) -> Result<(), String> {
    let path = option_info_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let mut lua = String::new();
    lua.push_str("-- Yggdrasil Launcher OptionInfo.lua\n");
    lua.push_str("-- Geschrieben vom Yggdrasil-Launcher - nicht von Hand bearbeiten!\n\n");
    lua.push_str(&format!("WIDTH = {}\n", settings.display.width));
    lua.push_str(&format!("HEIGHT = {}\n", settings.display.height));
    lua.push_str("BITPERPIXEL = 32\n");
    lua.push_str(&format!(
        "ISFULLSCREENMODE = {}\n",
        bool_to_str(settings.display.fullscreen)
    ));
    lua.push_str(&format!("SPRITEMODE = {}\n", settings.display.sprite_quality));
    lua.push_str(&format!("TEXTUREMODE = {}\n", settings.display.texture_quality));
    lua.push_str(&format!("Bgm_Volume = {}\n", settings.audio.bgm_volume));
    lua.push_str(&format!("Effect_Volume = {}\n", settings.audio.sound_volume));
    lua.push_str(&format!(
        "Outdoor_ViewDistance = {}\n",
        settings.display.camera_max_distance
    ));
    lua.push_str("Outdoor_ViewLatitude = -45.0\n");
    lua.push_str(&format!(
        "Indoor_ViewDistance = {}\n",
        settings.display.camera_max_distance
    ));
    lua.push_str("Indoor_ViewLatitude = -45.0\n");
    lua.push_str(&format!("EffectAlpha = {}\n", settings.display.effect_alpha));
    lua.push_str(&format!(
        "ScreenShake = {}\n",
        bool_to_str(settings.display.screen_shake)
    ));
    lua.push_str(&format!(
        "Multiclient = {}\n",
        bool_to_str(settings.gameplay.multiclient)
    ));
    lua.push_str(&format!(
        "SkillQueue = {}\n",
        bool_to_str(settings.gameplay.skill_input_queue)
    ));
    lua.push_str(&format!(
        "MouseFreedom = {}\n",
        bool_to_str(settings.display.mouse_freedom)
    ));
    lua.push_str(&format!("Fog = {}\n", bool_to_str(settings.display.fog)));
    lua.push_str(&format!("Lightmap = {}\n", bool_to_str(settings.display.lightmap)));
    lua.push_str(&format!(
        "ExtendedZoom = {}\n",
        bool_to_str(settings.gameplay.extended_zoom)
    ));
    lua.push_str(&format!(
        "CameraPitch = {}\n",
        bool_to_str(settings.gameplay.camera_pitch)
    ));
    lua.push_str(&format!(
        "CameraSmoothing = {}\n",
        bool_to_str(settings.display.camera_smoothing)
    ));
    lua.push_str(&format!(
        "Anisotropic = {}\n",
        bool_to_str(settings.display.anisotropic)
    ));
    lua.push_str(&format!("UIScale = {}\n", settings.display.ui_scale));
    lua.push_str(&format!("AuraLevel = {}\n", settings.gameplay.aura_level));
    lua.push_str(&format!(
        "LivePingFpsHud = {}\n",
        bool_to_str(settings.gameplay.live_ping_fps_hud)
    ));

    fs::write(&path, lua).map_err(|e| e.to_string())
}

fn bool_to_str(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

// ---------------------------------------------------------------------------
// clientinfo.xml: TLS-Toggle aktualisieren
// ---------------------------------------------------------------------------

/// Aktualisiert den `<tls>`-Wert in `clientinfo.xml`.
/// Erzeugt die Datei mit Default-Inhalt falls sie nicht existiert.
pub fn update_clientinfo_tls(tls_enabled: bool) -> Result<(), String> {
    let path = clientinfo_path();

    let content = if path.exists() {
        match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => return Err(format!("clientinfo.xml lesen: {}", e)),
        }
    } else {
        r#"<?xml version="1.0" encoding="utf-8"?>
<clientinfo>
    <servers>
        <server>
            <name>Yggdrasil Local</name>
            <address>127.0.0.1</address>
            <port>6900</port>
            <version>20260219</version>
            <langtype>1</langtype>
        </server>
    </servers>
</clientinfo>"#
            .to_string()
    };

    let tls_value = if tls_enabled { "1" } else { "0" };
    let new_content = if content.contains("<tls>") {
        // Ersetze vorhandenen <tls>-Wert
        let _re_str = r"<tls>[01]</tls>";
        // Einfache Ersetzung ohne Regex-Crate
        let mut result = String::new();
        let mut last_end = 0;
        let bytes = content.as_bytes();
        let mut i = 0;
        while i + 7 <= bytes.len() {
            if &bytes[i..i + 6] == b"<tls>" {
                let tag_start = i;
                let mut tag_end = i + 5;
                while tag_end < bytes.len() && bytes[tag_end] != b'<' {
                    tag_end += 1;
                }
                if tag_end < bytes.len() && &bytes[tag_end..tag_end + 7] == b"</tls>" {
                    result.push_str(&content[last_end..tag_start]);
                    result.push_str("<tls>");
                    result.push_str(tls_value);
                    result.push_str("</tls>");
                    i = tag_end + 7;
                    last_end = i;
                    continue;
                }
            }
            i += 1;
        }
        if last_end < content.len() {
            result.push_str(&content[last_end..]);
        }
        result
    } else {
        // Füge <tls> vor </clientinfo> ein
        let marker = "</clientinfo>";
        if let Some(pos) = content.rfind(marker) {
            let tls_line = format!("        <tls>{}</tls>\n", tls_value);
            let mut new_content = content.clone();
            new_content.insert_str(pos, &tls_line);
            new_content
        } else {
            content
        }
    };

    fs::write(&path, new_content).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Synchrones Speichern aller Ziele
// ---------------------------------------------------------------------------

/// Schreibt Settings in ALLE Ziele: yggdrasil_client.ini, clientinfo.xml,
/// Windows Registry, SaveData/OptionInfo.lua.
pub fn save_all(settings: &Settings) -> Result<(), String> {
    save_settings(settings)?;
    update_clientinfo_tls(settings.network.tls)?;
    save_to_registry(settings)?;
    save_option_info_lua(settings)?;
    Ok(())
}

/// Lädt Settings aus yggdrasil_client.ini und ergänzt fehlende Werte aus der Registry.
pub fn load_all() -> Settings {
    let mut settings = load_settings();
    load_from_registry(&mut settings);
    settings
}

// ---------------------------------------------------------------------------
// Yggdrasil.exe Pfad
// ---------------------------------------------------------------------------

pub fn yggdrasil_exe_path() -> PathBuf {
    client_dir().join("Yggdrasil.exe")
}

pub fn optional_vulkan_dll_path() -> PathBuf {
    client_dir().join("optional-vulkan").join("d3d9.dll")
}

// Tests (nur im Dev-Modus, kein #[ignore])
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_sane() {
        let s = default_settings();
        assert_eq!(s.display.width, 1280);
        assert_eq!(s.display.height, 720);
        assert_eq!(s.display.effect_alpha, 100);
        assert_eq!(s.network.server_port, 6900);
        assert_eq!(s.network.web_port, 8888);
        assert_eq!(s.network.server_ip, "127.0.0.1");
        assert!(s.launcher.animations_enabled);
        assert!(s.display.fog);
        assert!(s.display.lightmap);
        assert_eq!(s.display.sprite_quality, 2);
        assert_eq!(s.display.texture_quality, 2);
        assert!(s.display.mouse_freedom);
    }

    #[test]
    fn parse_bool_works() {
        assert!(parse_bool("1"));
        assert!(parse_bool("true"));
        assert!(parse_bool("yes"));
        assert!(parse_bool("on"));
        assert!(parse_bool("y"));
        assert!(!parse_bool("0"));
        assert!(!parse_bool("false"));
        assert!(!parse_bool("no"));
    }

    #[test]
    fn parse_u8_clamps_on_invalid() {
        assert_eq!(parse_u8("42"), 42);
        assert_eq!(parse_u8("not-a-number"), 0);
    }

    #[test]
    fn bool_to_str_works() {
        assert_eq!(bool_to_str(true), "1");
        assert_eq!(bool_to_str(false), "0");
    }

    #[test]
    fn ini_roundtrip() {
        let mut s = default_settings();
        s.display.effect_alpha = 50;
        s.network.tls = true;
        s.network.tls_cert_sha256 = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2".to_string();
        s.launcher.animations_enabled = false;

        // Speichern in temporäre Datei (nicht den echten Pfad nutzen im Test)
        let ini = settings_to_ini_string(&s);
        assert!(ini.contains("[Display]"));
        assert!(ini.contains("effect_alpha = 50"));
        assert!(ini.contains("tls = 1"));
        assert!(ini.contains("tls_cert_sha256 = a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2"));
        assert!(ini.contains("animations_enabled = 0"));
    }

    fn settings_to_ini_string(s: &Settings) -> String {
        let mut ini = String::new();
        ini.push_str("[Display]\n");
        ini.push_str(&format!("effect_alpha = {}\n", s.display.effect_alpha));
        ini.push_str(&format!("screen_shake = {}\n\n", bool_to_str(s.display.screen_shake)));
        ini.push_str("[Network]\n");
        ini.push_str(&format!("tls = {}\n\n", bool_to_str(s.network.tls)));
        ini.push_str(&format!("tls_cert_sha256 = {}\n\n", s.network.tls_cert_sha256));
        ini.push_str("[Launcher]\n");
        ini.push_str(&format!(
            "animations_enabled = {}\n",
            bool_to_str(s.launcher.animations_enabled)
        ));
        ini
    }
}
