//! Translates the player's own ROM to C on a computer, so that a slow device receives machine code
//! already compiled by an optimizing compiler. The output is derived from the game: personal use only.
//!
//! usage: rcg-export --rom game.gba --out DIR [--frames N] [--seeds FILE] [--autoplay]
//!
//! Writes DIR/*.c (compile them all into one shared library, see `compiler::load_precompiled`).
use recomp_runtime::{profile, PRECOMPILED_ABI};
use std::{fmt::Write as _, path::PathBuf};

/// `T 08001234` / `A 03001000 [source]` lines (comments with #), as written by the Monkey Ball tools.
fn read_seeds(text: &str) -> Result<Vec<u32>, String> {
    text.lines().map(|line| line.split('#').next().unwrap().trim()).filter(|line| !line.is_empty()).map(|line| {
        let mut words = line.split_whitespace();
        let thumb = match words.next() { Some("T") => 1, Some("A") => 0, _ => return Err(format!("Bad seed: {line}")) };
        let address = words.next().ok_or_else(|| format!("Bad seed: {line}"))?;
        Ok(u32::from_str_radix(address, 16).map_err(|e| format!("{line}: {e}"))? | thumb)
    }).collect()
}
/// Start and A pulses walk through titles and menus; then the d-pad moves around.
fn autoplay(frame: u64) -> u16 {
    if frame < 240 { return 0x3ff; }
    if frame < 2400 { return if frame % 90 < 4 { if frame / 90 % 2 == 1 { 0x3f7 } else { 0x3fe } } else { 0x3ff }; }
    if frame / 30 % 3 != 0 { 0x3bf } else { 0x3ff }
}
fn idle(_: u64) -> u16 { 0x3ff }

/// Block functions are named after their address: give each part its own names.
fn rename(source: &str, part: usize) -> String {
    let mut out = String::with_capacity(source.len() + source.len() / 16);
    let mut rest = source;
    while let Some(at) = rest.find("b_") {
        let bytes = rest.as_bytes();
        let starts = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        let block = starts && bytes.get(at + 2..at + 11).is_some_and(|b| b[..8].iter().all(u8::is_ascii_hexdigit) && b[8] == b'_');
        out.push_str(&rest[..at]);
        if block { let _ = write!(out, "p{part}"); }
        out.push_str("b_");
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out.replace("rcg_blocks", &format!("rcg_blocks_{part}")).replace("rcg_block_count", &format!("rcg_block_count_{part}"))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut rom, mut out, mut seeds, mut frames, mut script) = (None, None, Vec::new(), 600u64, idle as fn(u64) -> u16);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--rom" => rom = Some(PathBuf::from(value()?)),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--frames" => frames = value()?.parse().map_err(|e| format!("--frames: {e}"))?,
            "--seeds" => seeds = read_seeds(&std::fs::read_to_string(value()?).map_err(|e| format!("--seeds: {e}"))?)?,
            "--autoplay" => script = autoplay,
            _ => return Err(format!("Unknown argument {arg}")),
        }
    }
    let (rom, out) = (rom.ok_or("--rom is required")?, out.ok_or("--out is required")?);
    let rom = std::fs::read(&rom).map_err(|e| format!("{}: {e}", rom.display()))?;
    let digest = gba_core::ffta_rom::digest(&rom);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    for old in std::fs::read_dir(&out).map_err(|e| e.to_string())?.flatten() {
        if old.path().extension().is_some_and(|e| e == "c") { std::fs::remove_file(old.path()).map_err(|e| e.to_string())?; }
    }
    let machine = gba_core::Machine::new(rom);
    let snapshots = profile::run(&machine, &seeds, frames, script, &|message| eprintln!("{message}"));
    let mut table = format!(
        "#include <stdint.h>\nstruct RtApi;\ntypedef struct {{ uint32_t key; uint32_t (*func)(const struct RtApi*, void*); }} RcgBlock;\n#define EXPORT __attribute__((visibility(\"default\")))\n\
         EXPORT const uint32_t rcg_abi = {PRECOMPILED_ABI};\nEXPORT const char rcg_rom_sha256[] = \"{digest}\";\n\
         EXPORT const char rcg_personal_build[] = \"RECOMP_PERSONAL_BUILD\";\n\
         EXPORT const uint32_t rcg_part_count = {};\n", snapshots.len());
    let mut entries = String::new();
    let (mut total, mut files) = (0, 1);
    for (part, snapshot) in snapshots.iter().enumerate() {
        let view = snapshot.view(&machine.bus.rom);
        let list: Vec<_> = snapshot.seeds.iter().copied().collect();
        let mut analysis = recomp_core::analyze::analyze(&view, &list);
        // Every part but the last exists for the RAM code only it saw.
        if part + 1 < snapshots.len() { analysis.blocks.retain(|block| snapshot.seeds.contains(&block.key())); }
        total += analysis.blocks.len();
        let mut chunk = 0;
        recomp_core::emit::emit_c_chunked(&analysis, &view, 1 << 20, |source, _| {
            chunk += 1;
            files += 1;
            std::fs::write(out.join(format!("rcg_{part:03}_{chunk:03}.c")), rename(source, part)).map_err(|e| e.to_string())
        })?;
        let _ = writeln!(table, "extern const RcgBlock rcg_blocks_{part}[]; extern const uint64_t rcg_block_count_{part};");
        let _ = write!(entries, " {{ rcg_blocks_{part}, &rcg_block_count_{part} }},");
    }
    let _ = writeln!(table, "EXPORT const struct {{ const RcgBlock *blocks; const uint64_t *count; }} rcg_parts[] = {{{entries} }};");
    std::fs::write(out.join("rcg_table.c"), table).map_err(|e| e.to_string())?;
    println!("{total} blocks, {} memory snapshots, {files} C files in {}", snapshots.len(), out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_block_names_are_renamed() {
        let source = "uint32_t b_08000000_a(int b_x){ sub_08000000_t(); return b_03001234_t(); } rcg_blocks[] rcg_block_count";
        assert_eq!(rename(source, 2),
            "uint32_t p2b_08000000_a(int b_x){ sub_08000000_t(); return p2b_03001234_t(); } rcg_blocks_2[] rcg_block_count_2");
    }
    #[test]
    fn seeds_carry_the_thumb_bit() {
        assert_eq!(read_seeds("# note\nT 08001234\nA 03000000 08332E98 # overlay\n").unwrap(), [0x08001235, 0x03000000]);
        assert!(read_seeds("X 1").is_err());
    }
}
