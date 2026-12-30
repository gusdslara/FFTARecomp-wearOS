//! Dispatch loop: native blocks first, interpreter for the rest, background compilation of what
//! the interpreter had to cover.
use crate::{cache, compiler::{self, BlockFn, NativeCode}, profile, CACHE_TAG};
use gba_core::{cpu::FLAG_I, Machine};
use std::{collections::{BTreeSet, HashMap}, path::{Path, PathBuf}, sync::mpsc::{channel, Receiver}, time::Instant};

pub const MAX_STEPS: u64 = 5_000_000;

/// Game-specific exceptions to native dispatch.
pub trait Hooks {
    /// True when the instruction at `pc` must run in the interpreter.
    fn interprets(&mut self, machine: &mut Machine, pc: u32) -> bool;
}
pub struct NoHooks;
impl Hooks for NoHooks {
    fn interprets(&mut self, _: &mut Machine, _: u32) -> bool { false }
}

pub struct Runner {
    code: Option<NativeCode>,
    extensions: Vec<NativeCode>,
    /// Other translations of an address whose RAM contents changed since (overlays). The block's own
    /// content guard rejects the wrong one; the loop then tries the next.
    variants: HashMap<u32, Vec<BlockFn>>,
    /// Rejected contents of an address and how many translations refused them in a row.
    rejected: HashMap<u32, (u64, usize)>,
    pending: Option<Receiver<Result<NativeCode, String>>>,
    missed: BTreeSet<u32>,
    pub adaptive: bool,
    pub cache_dir: Option<PathBuf>,
    pub cache_hit: bool,
    /// The code came compiled from a computer: nothing was translated on this device.
    pub precompiled: bool,
    pub native_blocks: u64,
    pub fallback_steps: u64,
    pub prepare_ms: u64,
    rom_key: String,
}

impl Runner {
    pub fn new(rom: &[u8]) -> Self {
        Self {
            code: None, extensions: Vec::new(), variants: HashMap::new(), rejected: HashMap::new(), pending: None, missed: BTreeSet::new(),
            adaptive: cfg!(target_os = "android"), cache_dir: None, cache_hit: false, precompiled: false,
            native_blocks: 0, fallback_steps: 0, prepare_ms: 0, rom_key: gba_core::ffta_rom::digest(rom),
        }
    }
    /// SHA-256 of the ROM.
    pub fn rom_key(&self) -> &str { &self.rom_key }
    pub fn ready(&self) -> bool { self.code.is_some() }
    pub fn block_count(&self) -> usize { self.code.as_ref().map_or(0, |code| code.blocks.len()) }

    /// Uses code compiled on a computer when `library` exists and matches this ROM.
    pub fn load_precompiled(&mut self, library: &Path) -> Result<(), String> {
        let start = Instant::now();
        let parts = compiler::load_precompiled(library, &self.rom_key)?;
        self.code = None;
        self.variants.clear();
        self.extensions.clear();
        for part in parts { self.merge(part); }
        self.precompiled = true;
        self.prepare_ms = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Loads the sealed cache or translates and compiles the game on this device.
    /// `seeds` are code addresses known beforehand (bit 0 = Thumb).
    pub fn prepare(&mut self, machine: &Machine, seeds: &[u32], script: fn(u64) -> u16, status: &dyn Fn(String)) -> Result<(), String> {
        let start = Instant::now();
        let base = self.cache_path("base");
        let hit = base.as_deref().is_some_and(cache::valid);
        // Only the current build's cache for the current ROM is kept.
        if let Some(directory) = &self.cache_dir { cache::sweep_stale(directory, CACHE_TAG, &self.rom_key, hit); }
        if hit {
            if let Ok(code) = compiler::load_object(base.as_deref().unwrap()) {
                self.merge(code);
                for index in 0..cache::MAX_HOT {
                    let Some(hot) = self.cache_path(&format!("hot-{index}")) else { break };
                    if cache::valid(&hot) { if let Ok(code) = compiler::load_object(&hot) { self.merge(code); } }
                }
                self.cache_hit = true;
                self.prepare_ms = start.elapsed().as_millis() as u64;
                status("Ready (cached game)".into());
                return Ok(());
            }
        }
        let snapshots = profile::run(machine, seeds, profile::DEVICE_FRAMES, script, status);
        status("Discovering native ARM/Thumb blocks...".into());
        let snapshot = snapshots.last().ok_or("Empty profile")?;
        let view = snapshot.view(&machine.bus.rom);
        let analysis = recomp_core::analyze::analyze(&view, &snapshot.seeds.iter().copied().collect::<Vec<_>>());
        let code = compiler::compile(&analysis, &view, base.as_deref(), |done, total| {
            status(format!("Compiling native blocks: {done}/{total}"));
        })?;
        self.merge(code);
        if let Some(path) = &base { cache::seal(path)?; }
        self.prepare_ms = start.elapsed().as_millis() as u64;
        status(format!("Ready: {} native blocks, {} ms", self.block_count(), self.prepare_ms));
        Ok(())
    }

    fn cache_path(&self, kind: &str) -> Option<PathBuf> {
        let directory = self.cache_dir.as_ref()?;
        std::fs::create_dir_all(directory).ok()?;
        Some(directory.join(format!("{kind}-{CACHE_TAG}-{}.o", self.rom_key)))
    }

    /// The newest translation of an address wins; older ones stay as variants.
    fn merge(&mut self, code: NativeCode) {
        let Some(primary) = &mut self.code else { self.code = Some(code); return };
        for (&key, &block) in &code.blocks {
            if let Some(old) = primary.blocks.insert(key, block) {
                if key >> 24 != 8 { self.variants.entry(key).or_default().push(old); }
            }
        }
        self.extensions.push(code);
    }

    /// Runs one video frame.
    pub fn frame(&mut self, m: &mut Machine, hooks: &mut impl Hooks) -> Result<(), String> {
        m.bus.frame_ready = false;
        let mut previous_end = u32::MAX;
        for _ in 0..MAX_STEPS {
            if m.bus.frame_ready { break; }
            let pc = m.cpu.regs[15];
            let key = pc | m.cpu.thumb() as u32;
            let native = if m.bus.halted
                || (pc == gba_core::machine::IRQ_RETURN_ADDR && m.cpu.mode() == gba_core::Mode::Irq)
                || (m.bus.irq_pending() && !m.cpu.flag(FLAG_I))
                || hooks.interprets(m, pc) { None }
                else { self.code.as_ref().and_then(|code| code.blocks.get(&key)).copied() };
            if let Some(function) = native {
                if let Some(h) = m.bus.mp2k.as_deref() {
                    if h.active && h.hook_match(key) { m.bus.mp2k_frame_hook(key); }
                }
                m.guard_miss = 0;
                function(&gba_core::capi::RT_API, m as *mut _ as *mut _);
                self.native_blocks += 1;
                if m.guard_miss != 0 { self.guard_missed(m.guard_miss, m.guard_found); }
                previous_end = u32::MAX;
            } else {
                if self.adaptive && pc != previous_end && matches!(pc >> 24, 2 | 3 | 8) && self.missed.len() < 2048
                    && self.code.as_ref().is_some_and(|code| !code.blocks.contains_key(&key)) {
                    self.missed.insert(key);
                }
                previous_end = pc.wrapping_add(if m.cpu.thumb() { 2 } else { 4 });
                m.step();
                self.fallback_steps += 1;
            }
        }
        if !m.bus.frame_ready { return Err(format!("Frame stalled at PC {:08x}", m.cpu.regs[15])); }
        Ok(())
    }

    /// The RAM under a block changed: the next entry tries another translation of the address. When
    /// every one refused the same contents, those contents are queued for compilation.
    #[cold]
    fn guard_missed(&mut self, key: u32, contents: u64) {
        let Some(code) = &mut self.code else { return };
        let mut translations = 1;
        if let (Some(others), Some(current)) = (self.variants.get_mut(&key), code.blocks.get_mut(&key)) {
            translations += others.len();
            others.push(std::mem::replace(current, others[0]));
            others.remove(0);
        }
        let (last, count) = self.rejected.entry(key).or_insert((contents, 0));
        if *last != contents { (*last, *count) = (contents, 0); }
        *count += 1;
        if *count >= translations && self.adaptive && self.missed.len() < 2048 { self.missed.insert(key); }
    }

    /// Call between frames: takes finished background code and, now and then, starts another round.
    pub fn collect(&mut self, status: &dyn Fn(String)) {
        match self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            Some(Ok(code)) => { self.pending = None; self.merge(code); }
            Some(Err(error)) => {
                self.pending = None;
                status(format!("Background compiler: {error}; interpreter remains available"));
            }
            None => {}
        }
    }
    pub fn compile_missed(&mut self, m: &Machine) {
        if !self.adaptive || self.pending.is_some() || self.code.is_none() || self.missed.is_empty()
            || self.extensions.len() >= cache::MAX_HOT { return; }
        let seeds = std::mem::take(&mut self.missed);
        let (rom, ewram, iwram) = (m.bus.rom.clone(), m.bus.ewram.clone(), m.bus.iwram.clone());
        // Code from a computer has no `base` object here, so its hot objects are not cached either.
        let object = if self.precompiled { None } else { self.cache_path(&format!("hot-{}", self.extensions.len())) };
        let (tx, rx) = channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            #[cfg(target_os = "android")]
            unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10); }
            let view = recomp_core::analyze::View { rom: &rom, ewram: Some(&ewram), iwram: Some(&iwram), bios: None };
            let mut analysis = recomp_core::analyze::analyze(&view, &seeds.iter().copied().collect::<Vec<_>>());
            // Only observed misses are compiled; generated RAM blocks keep content guards.
            analysis.blocks.retain(|block| seeds.contains(&block.key()));
            let result = compiler::compile(&analysis, &view, object.as_deref(), |_, _| {}).and_then(|code| {
                if let Some(path) = &object { cache::seal(path)?; }
                Ok(code)
            });
            let _ = tx.send(result);
        });
    }
    /// Blocks until the running background compilation (if any) is merged. For tests and exports.
    pub fn settle(&mut self) {
        if let Some(rx) = self.pending.take() { if let Ok(Ok(code)) = rx.recv() { self.merge(code); } }
    }
}
