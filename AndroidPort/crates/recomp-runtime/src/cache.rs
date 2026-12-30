//! Sealed object cache: `<kind>-<build tag>-<rom>.o` with a `.sha256` beside each object.
use std::path::Path;

pub const MAX_HOT: usize = 32;

/// Deletes compiled objects (`base-*`/`hot-*` `.o` and their `.sha256`) that
/// are not the current build tag + ROM key. With `keep_hot=false` (base cache
/// miss, a recompilation follows) the current hot objects are deleted too.
pub fn sweep_stale(directory: &Path, tag: &str, key: &str, keep_hot: bool) {
    let Ok(entries) = std::fs::read_dir(directory) else { return };
    let suffix = format!("-{tag}-{key}");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(stem) = name.strip_suffix(".o").or_else(|| name.strip_suffix(".sha256")) else { continue };
        let current = if let Some(kind) = stem.strip_suffix(&suffix) {
            kind == "base"
                || (keep_hot
                    && kind.strip_prefix("hot-").and_then(|i| i.parse::<usize>().ok()).is_some_and(|i| i < MAX_HOT))
        } else {
            false
        };
        if !current && (stem.starts_with("base-") || stem.starts_with("hot-")) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn seal(path: &Path) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    std::fs::write(path.with_extension("sha256"), gba_core::ffta_rom::digest(&data)).map_err(|e| e.to_string())
}

pub fn valid(path: &Path) -> bool {
    if !std::fs::metadata(path).is_ok_and(|meta| meta.len() > 0 && meta.len() < 64 * 1024 * 1024) {
        return false;
    }
    match (std::fs::read(path), std::fs::read_to_string(path.with_extension("sha256"))) {
        (Ok(data), Ok(hash)) => gba_core::ffta_rom::digest(&data) == hash,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_compiled_caches_are_swept() {
        let dir = std::env::temp_dir().join(format!("recomp-cache-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let files = ["base-new-rom.o", "base-new-rom.sha256", "hot-0-new-rom.o", "hot-0-new-rom.sha256",
            "base-old-rom.o", "base-old-rom.sha256", "hot-3-old-rom.o", "base-new-other.o", "hot-99-new-rom.o",
            "audio.bin", "notes.o"];
        for file in files { std::fs::write(dir.join(file), b"x").unwrap(); }
        let left = |dir: &Path| {
            let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        sweep_stale(&dir, "new", "rom", true);
        assert_eq!(left(&dir), ["audio.bin", "base-new-rom.o", "base-new-rom.sha256", "hot-0-new-rom.o", "hot-0-new-rom.sha256", "notes.o"]);
        sweep_stale(&dir, "new", "rom", false);
        assert_eq!(left(&dir), ["audio.bin", "base-new-rom.o", "base-new-rom.sha256", "notes.o"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_changed_object_breaks_its_seal() {
        let path = std::env::temp_dir().join(format!("recomp-seal-{}.o", std::process::id()));
        std::fs::write(&path, b"code").unwrap();
        assert!(!valid(&path));
        seal(&path).unwrap();
        assert!(valid(&path));
        std::fs::write(&path, b"c0de").unwrap();
        assert!(!valid(&path));
        let _ = std::fs::remove_file(path.with_extension("sha256"));
        let _ = std::fs::remove_file(path);
    }
}
