//! Runs a ROM without a screen: timings, per-frame hashes and pictures.
//! play ROM --frames N [--seeds FILE] [--interp | --library FILE] [--shots DIR] [--hashes FILE] [--adaptive]
use recomp_runtime::{NoHooks, Runner};
use std::{fmt::Write as _, path::PathBuf};
fn autoplay(frame: u64) -> u16 {
    if frame < 240 { return 0x3ff; }
    if frame < 2400 { return if frame % 90 < 4 { if frame / 90 % 2 == 1 { 0x3f7 } else { 0x3fe } } else { 0x3ff }; }
    if frame / 30 % 3 != 0 { 0x3bf } else { 0x3ff }
}
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let rom = std::fs::read(args.next().ok_or("ROM?")?).map_err(|e| e.to_string())?;
    let mut seeds = Vec::new();
    let (mut frames, mut interp, mut library, mut shots, mut hashes, mut adaptive) = (3600u64, false, None, None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--frames" => frames = args.next().unwrap().parse().unwrap(),
            "--interp" => interp = true,
            "--seeds" => seeds = recomp_runtime::profile::read_seeds(&std::fs::read_to_string(args.next().unwrap()).map_err(|e| e.to_string())?)?,
            "--adaptive" => adaptive = true,
            "--library" => library = args.next().map(PathBuf::from),
            "--shots" => shots = args.next().map(PathBuf::from),
            "--hashes" => hashes = args.next(),
            _ => return Err(arg),
        }
    }
    let mut machine = Box::new(gba_core::Machine::new(rom));
    let mut runner = Runner::new(&machine.bus.rom);
    runner.adaptive = adaptive;
    if let Some(library) = &library { runner.load_precompiled(library)?; }
    else if !interp { runner.prepare(&machine, &seeds, |_| 0x3ff, &|_| {})?; }
    println!("{} blocks, prepared in {} ms", runner.block_count(), runner.prepare_ms);
    let (mut out, mut worst, mut window) = (String::new(), 0f64, std::time::Instant::now());
    let mut last = (0, 0);
    for frame in 0..frames {
        machine.bus.keys = autoplay(frame);
        let start = std::time::Instant::now();
        runner.frame(&mut machine, &mut NoHooks)?;
        worst = worst.max(start.elapsed().as_secs_f64() * 1e3);
        machine.bus.audio_buf.clear();
        if frame % 120 == 0 { runner.collect(&|m| println!("{m}")); runner.compile_missed(&machine); }
        if hashes.is_some() {
            let mut h = machine.bus.framebuffer.iter().fold(0xcbf29ce484222325u64, |h, &p| (h ^ p as u64).wrapping_mul(0x100000001b3));
            for part in [&machine.bus.iwram, &machine.bus.ewram] { h = part.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3)); }
            let _ = writeln!(out, "{frame} {h:016x}");
        }
        if frame % 300 == 299 {
            println!("frame {:5}: {:.2} ms/frame, worst {:.2}, {} native entries and {} interpreted instructions per frame", frame + 1,
                window.elapsed().as_secs_f64() * 1e3 / 300., worst, (runner.native_blocks - last.0) / 300, (runner.fallback_steps - last.1) / 300);
            last = (runner.native_blocks, runner.fallback_steps);
            if let Some(dir) = &shots {
                let mut ppm = b"P6 240 160 255\n".to_vec();
                for &p in &machine.bus.framebuffer { for shift in [0, 5, 10] { ppm.push(((p >> shift & 31) as u32 * 255 / 31) as u8); } }
                std::fs::write(dir.join(format!("{:05}.ppm", frame + 1)), ppm).map_err(|e| e.to_string())?;
            }
            (window, worst) = (std::time::Instant::now(), 0.);
        }
    }
    if let Some(path) = hashes { std::fs::write(path, out).map_err(|e| e.to_string())?; }
    Ok(())
}
