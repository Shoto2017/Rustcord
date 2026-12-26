use crate::config::AppConfig;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_TEXTURE_BYTES: u64 = 2 * 1024 * 1024; // 2 MB safety cap per texture
static TEXTURE_NAMES_CACHE: OnceLock<Mutex<Option<Vec<String>>>> = OnceLock::new();

pub fn invalidate_texture_names_cache() {
    if let Some(lock) = TEXTURE_NAMES_CACHE.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

const DEFAULT_SPARK_ORANGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <radialGradient id="g1" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#fff7ed"/>
      <stop offset="45%" stop-color="#f97316"/>
      <stop offset="100%" stop-color="#ce422b" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <path d="M32 4 L38 26 L60 32 L38 38 L32 60 L26 38 L4 32 L26 26 Z" fill="url(#g1)"/>
</svg>"##;

const DEFAULT_SPARK_GOLD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path d="M32 6 L37 25 L56 18 L41 32 L56 46 L37 39 L32 58 L27 39 L8 46 L23 32 L8 18 L27 25 Z" fill="#facc15" stroke="#fef08a" stroke-width="2"/>
</svg>"##;

const DEFAULT_EMBER_SHARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <polygon points="32,6 50,32 32,58 14,32" fill="#ea580c" stroke="#fdba74" stroke-width="3"/>
</svg>"##;

const DEFAULT_RUST_GEAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <circle cx="32" cy="32" r="21" fill="none" stroke="#ce422b" stroke-width="8" stroke-dasharray="8 4"/>
  <circle cx="32" cy="32" r="14" fill="#181110" stroke="#f97316" stroke-width="3"/>
  <circle cx="32" cy="32" r="5" fill="#fdba74"/>
</svg>"##;

pub fn particles_dir() -> PathBuf {
    AppConfig::particles_dir()
}

/// Seeds default spark SVG textures into `%APPDATA%\Rustcord\particles\` on first run.
pub fn ensure_default_textures() {
    let dir = particles_dir();
    let marker = dir.join(".defaults_created");
    if marker.exists() {
        return;
    }
    let _ = fs::create_dir_all(&dir);
    let defaults = [
        ("spark_orange.svg", DEFAULT_SPARK_ORANGE),
        ("spark_gold.svg", DEFAULT_SPARK_GOLD),
        ("ember_shard.svg", DEFAULT_EMBER_SHARD),
        ("rust_gear.svg", DEFAULT_RUST_GEAR),
    ];
    for (name, content) in defaults {
        let p = dir.join(name);
        if !p.exists() {
            let _ = fs::write(p, content);
        }
    }
    let _ = fs::write(marker, "1");
}

fn mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "svg" => Some("image/svg+xml"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

/// Lists valid image texture filenames in `%APPDATA%\Rustcord\particles\` without reading file bytes.
pub fn list_texture_names() -> Vec<String> {
    let lock = TEXTURE_NAMES_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(ref cached) = *guard {
            return cached.clone();
        }
    }

    ensure_default_textures();
    let dir = particles_dir();
    let mut names = Vec::new();

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();

        for path in paths {
            let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            if mime_for_ext(ext).is_none() {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_TEXTURE_BYTES {
                continue;
            }
            if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                names.push(fname.to_string());
            }
        }
    }

    if let Ok(mut guard) = lock.lock() {
        *guard = Some(names.clone());
    }
    names
}

/// Loads all valid image textures from `%APPDATA%\Rustcord\particles\` as data URLs.
/// Returns `(data_urls, filenames)`.
pub fn load_textures() -> (Vec<String>, Vec<String>) {
    ensure_default_textures();
    let dir = particles_dir();
    let mut data_urls = Vec::new();
    let mut names = Vec::new();

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();

        for path in paths {
            let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(mime) = mime_for_ext(ext) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_TEXTURE_BYTES {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                let b64 = base64_encode(&bytes);
                data_urls.push(format!("data:{mime};base64,{b64}"));
                if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                    names.push(fname.to_string());
                }
            }
        }
    }

    if let Ok(mut guard) = TEXTURE_NAMES_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(names.clone());
    }
    (data_urls, names)
}

pub fn load_textures_json() -> (String, Vec<String>) {
    let (urls, names) = load_textures();
    let json = serde_json::to_string(&urls).unwrap_or_else(|_| "[]".to_string());
    (json, names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base64_encode() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"Rustcord"), "UnVzdGNvcmQ=");
    }
}
