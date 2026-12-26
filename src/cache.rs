use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const CACHE_SUBPATHS: &[&str] = &[
    "EBWebView\\Default\\Cache",
    "EBWebView\\Default\\Code Cache",
    "EBWebView\\Default\\GPUCache",
    "EBWebView\\Default\\DawnGraphiteCache",
    "EBWebView\\Default\\DawnWebGPUCache",
    "EBWebView\\Default\\Service Worker\\CacheStorage",
    "EBWebView\\Default\\Service Worker\\ScriptCache",
    "EBWebView\\GrShaderCache",
    "EBWebView\\GraphiteDawnCache",
    "EBWebView\\ShaderCache",
];

#[derive(Debug, Clone, Serialize)]
pub struct CacheStats {
    pub cache_bytes: u64,
    pub total_bytes: u64,
    pub data_dir: String,
}

fn dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(current) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&current) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(meta) = entry.metadata() {
                    if meta.is_dir() {
                        stack.push(p);
                    } else {
                        total = total.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    total
}

pub fn get_cache_stats(webview_dir: &Path) -> CacheStats {
    let mut cache_bytes = 0u64;
    let mut total_bytes = 0u64;

    if webview_dir.exists() {
        let cache_roots: Vec<PathBuf> = CACHE_SUBPATHS
            .iter()
            .map(|sub| webview_dir.join(sub))
            .collect();
        let mut stack: Vec<(PathBuf, bool)> = vec![(webview_dir.to_path_buf(), false)];
        while let Some((current, in_cache)) = stack.pop() {
            let is_cache_dir = in_cache || cache_roots.iter().any(|r| r == &current);
            if let Ok(entries) = fs::read_dir(&current) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_dir() {
                            stack.push((p, is_cache_dir));
                        } else {
                            let len = meta.len();
                            total_bytes = total_bytes.saturating_add(len);
                            if is_cache_dir {
                                cache_bytes = cache_bytes.saturating_add(len);
                            }
                        }
                    }
                }
            }
        }
    }

    CacheStats {
        cache_bytes,
        total_bytes,
        data_dir: webview_dir.display().to_string(),
    }
}

fn remove_best_effort(path: &Path) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    remove_best_effort(&p);
                    let _ = fs::remove_dir(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
    let _ = fs::remove_dir(path);
}

fn remove_dir_with_retries(path: &Path) {
    for attempt in 0..6 {
        if !path.exists() {
            return;
        }
        if fs::remove_dir_all(path).is_ok() {
            return;
        }
        if attempt < 5 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    // Final best-effort sweep so one locked file doesn't preserve hundreds of MB of unlocked cache files
    if path.exists() {
        remove_best_effort(path);
    }
}

/// Clears disposable WebView2 caches without deleting cookies/auth/LocalStorage.
/// Best run before WebView2 initializes (e.g. on restart) so files are unlocked.
pub fn clear_cache_dirs(webview_dir: &Path) -> u64 {
    let mut freed = 0u64;
    for sub in CACHE_SUBPATHS {
        let target: PathBuf = webview_dir.join(sub);
        if target.exists() {
            let size_before = dir_size(&target);
            remove_dir_with_retries(&target);
            let size_after = dir_size(&target);
            freed = freed.saturating_add(size_before.saturating_sub(size_after));
        }
    }
    freed
}

/// Deletes the entire WebView2 profile directory (will log the user out).
pub fn reset_entire_profile(webview_dir: &Path) {
    remove_dir_with_retries(webview_dir);
    let _ = fs::create_dir_all(webview_dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clear_cache_preserves_profile_data() {
        let tmp = std::env::temp_dir().join(format!(
            "rustcord_cache_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let cache_dir = tmp.join("EBWebView\\Default\\Cache");
        let auth_dir = tmp.join("EBWebView\\Default\\Local Storage");
        fs::create_dir_all(&cache_dir).unwrap();
        fs::create_dir_all(&auth_dir).unwrap();
        fs::write(cache_dir.join("data_0"), vec![1u8; 4096]).unwrap();
        fs::write(auth_dir.join("session"), b"token_preserved").unwrap();

        let before = get_cache_stats(&tmp);
        assert_eq!(before.cache_bytes, 4096);
        assert!(before.total_bytes > 4096);

        let freed = clear_cache_dirs(&tmp);
        assert_eq!(freed, 4096);
        assert!(auth_dir.join("session").exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
