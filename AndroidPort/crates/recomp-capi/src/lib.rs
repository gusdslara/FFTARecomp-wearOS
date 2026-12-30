//! C interface to the recompiler. See `include/recomp_gba.h`, the contract of every function here.
#![allow(clippy::missing_safety_doc)]
use gba_core::{mem::FrameStart, Machine};
use recomp_runtime::{NoHooks, Runner};
use std::{ffi::{c_char, c_void, CStr}, path::{Path, PathBuf}};

/// Frames the battery memory must stay unchanged before it is written (a save takes several writes).
const SAVE_SETTLE: u32 = 30;

#[repr(C)]
pub struct Options {
    rom: *const c_char, save: *const c_char, cache_dir: *const c_char, precompiled: *const c_char,
    seeds: *const u32, seed_count: usize, interpret: bool,
    status: Option<extern "C" fn(*mut c_void, *const c_char)>, user: *mut c_void,
}
#[repr(C)]
pub struct Memory { io: *const u8, palette: *const u8, vram: *const u8, oam: *const u8, ewram: *const u8, iwram: *const u8 }
#[repr(C)]
pub struct Stats { native: bool, precompiled: bool, cache_hit: bool, blocks: u32, native_runs: u64, interpreted: u64, prepare_ms: u64 }
type FrameStartCallback = extern "C" fn(*mut c_void, *const Memory) -> bool;

pub struct Game {
    machine: Box<Machine>,
    runner: Runner,
    interpret: bool,
    audio: Vec<i16>,
    save: Option<PathBuf>,
    /// Battery contents on disk, contents seen last, and for how many frames they have not changed.
    written: Vec<u8>,
    seen: Vec<u8>,
    settled: u32,
}

unsafe fn text<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() { None } else { CStr::from_ptr(p).to_str().ok() }
}
fn memory(bus: &gba_core::MemMap) -> Memory {
    Memory { io: bus.io.as_ptr(), palette: bus.palette.as_ptr(), vram: bus.vram.as_ptr(), oam: bus.oam.as_ptr(),
        ewram: bus.ewram.as_ptr(), iwram: bus.iwram.as_ptr() }
}
/// Replaces the file only when the new contents are completely on disk.
fn replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let mut file = std::fs::File::create(&part)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(&part, path)
}

impl Game {
    pub fn open(rom: Vec<u8>, save: Option<PathBuf>) -> Result<Self, String> {
        if rom.len() < 192 { return Err("Not a GBA ROM".into()); }
        gba_core::mem::set_extra(0);
        gba_core::mem::set_extra_y(0);
        let mut runner = Runner::new(&rom);
        runner.adaptive = true;
        let mut game = Self { machine: Box::new(Machine::new(rom)), runner, interpret: false, audio: Vec::new(),
            save, written: Vec::new(), seen: Vec::new(), settled: 0 };
        if let Some(path) = &game.save {
            match std::fs::read(path) {
                Ok(data) => game.machine.bus.load_save_data(&data),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                // Never start blank over a save that exists but cannot be read.
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
        game.written = game.machine.bus.save_data().unwrap_or(&[]).to_vec();
        game.seen = game.written.clone();
        Ok(game)
    }
    pub fn frame(&mut self, pressed: u16, render: bool) -> Result<(), String> {
        let m = &mut *self.machine;
        m.bus.keys = !pressed & 0x3ff;
        m.bus.skip_render = !render;
        if self.interpret { m.run_frame(recomp_runtime::MAX_STEPS); }
        else {
            self.runner.collect(&|_| {});
            self.runner.frame(m, &mut NoHooks)?;
            if m.bus.frames % 120 == 0 { self.runner.compile_missed(m); }
        }
        self.audio.append(&mut m.bus.audio_buf);
        // A shell that does not read the sound must not grow this forever (half a second).
        if self.audio.len() > 65536 { self.audio.drain(..self.audio.len() - 65536); }
        if self.save.is_some() {
            let now = m.bus.save_data().unwrap_or(&[]);
            if now != self.seen { self.seen.clear(); self.seen.extend_from_slice(now); self.settled = 0; }
            else if self.settled <= SAVE_SETTLE {
                self.settled += 1;
                if self.settled == SAVE_SETTLE { let _ = self.flush(); }
            }
        }
        Ok(())
    }
    pub fn flush(&mut self) -> std::io::Result<()> {
        let (Some(path), Some(now)) = (&self.save, self.machine.bus.save_data()) else { return Ok(()) };
        if now != self.written {
            replace(path, now)?;
            self.written = now.to_vec();
        }
        Ok(())
    }
    pub fn reset(&mut self) {
        let (rom, save, start) = (std::mem::take(&mut self.machine.bus.rom),
            self.machine.bus.save_data().map(<[u8]>::to_vec), self.machine.bus.frame_start.take());
        self.machine = Box::new(Machine::new(rom));
        if let Some(save) = save { self.machine.bus.load_save_data(&save); }
        self.machine.bus.frame_start = start;
        self.audio.clear();
    }
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        self.machine.load_state(data)?;
        self.audio.clear();
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "C" fn rcg_open(options: *const Options, error: *mut c_char, error_size: usize) -> *mut Game {
    let o = &*options;
    let status = |message: String| if let Some(status) = o.status {
        if let Ok(message) = std::ffi::CString::new(message) { status(o.user, message.as_ptr()); }
    };
    let open = || -> Result<Game, String> {
        let rom = text(o.rom).ok_or("No ROM path")?;
        let rom = std::fs::read(rom).map_err(|e| format!("{rom}: {e}"))?;
        let mut game = Game::open(rom, text(o.save).map(Into::into))?;
        game.interpret = o.interpret;
        if o.interpret { return Ok(game); }
        if let Some(library) = text(o.precompiled) {
            match game.runner.load_precompiled(Path::new(library)) {
                Ok(()) => return Ok(game),
                Err(reason) => status(reason),
            }
        }
        game.runner.cache_dir = text(o.cache_dir).map(Into::into);
        let seeds = if o.seeds.is_null() { &[] } else { std::slice::from_raw_parts(o.seeds, o.seed_count) };
        // Slow beats not at all: without a compiler the runner interprets every instruction.
        if let Err(reason) = game.runner.prepare(&game.machine, seeds, |_| 0x3ff, &status) {
            status(format!("Not recompiled, interpreting: {reason}"));
        }
        Ok(game)
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(open)).unwrap_or_else(|_| Err("Internal error".into()));
    match result {
        Ok(game) => Box::into_raw(Box::new(game)),
        Err(message) => {
            if !error.is_null() && error_size > 0 {
                let mut n = message.len().min(error_size - 1);
                while !message.is_char_boundary(n) { n -= 1; }
                std::ptr::copy_nonoverlapping(message.as_ptr(), error as *mut u8, n);
                *error.add(n) = 0;
            }
            std::ptr::null_mut()
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn rcg_close(game: *mut Game) {
    if !game.is_null() { let _ = Box::from_raw(game).flush(); }
}
#[no_mangle]
pub unsafe extern "C" fn rcg_reset(game: *mut Game) { (*game).reset() }
#[no_mangle]
pub unsafe extern "C" fn rcg_frame(game: *mut Game, keys: u16, render: bool) -> bool { (*game).frame(keys, render).is_ok() }
#[no_mangle]
pub unsafe extern "C" fn rcg_set_interpret(game: *mut Game, interpret: bool) { (*game).interpret = interpret }
#[no_mangle]
pub unsafe extern "C" fn rcg_framebuffer(game: *const Game) -> *const u16 { (*game).machine.bus.framebuffer.as_ptr() }
#[no_mangle]
pub unsafe extern "C" fn rcg_read_audio(game: *mut Game, out: *mut i16, max_pairs: usize) -> usize {
    let audio = &mut (*game).audio;
    let n = (audio.len() / 2).min(max_pairs);
    std::ptr::copy_nonoverlapping(audio.as_ptr(), out, n * 2);
    audio.drain(..n * 2);
    n
}
#[no_mangle]
pub unsafe extern "C" fn rcg_memory(game: *const Game, out: *mut Memory) { *out = memory(&(*game).machine.bus) }
#[no_mangle]
pub unsafe extern "C" fn rcg_set_frame_start(game: *mut Game, callback: Option<FrameStartCallback>, user: *mut c_void) {
    struct User(*mut c_void);
    // The handle's contract: one thread at a time.
    unsafe impl Send for User {}
    unsafe impl Sync for User {}
    impl User { fn get(&self) -> *mut c_void { self.0 } }
    let bus = &mut (*game).machine.bus;
    let user = User(user);
    bus.frame_start = callback.map(|callback| {
        Box::new(move |bus: &gba_core::MemMap| callback(user.get(), &memory(bus))) as FrameStart
    });
    bus.hide_objects = false;
}
#[no_mangle]
pub unsafe extern "C" fn rcg_save_state(game: *const Game, path: *const c_char) -> bool {
    text(path).is_some_and(|path| replace(Path::new(path), &(*game).machine.save_state()).is_ok())
}
#[no_mangle]
pub unsafe extern "C" fn rcg_load_state(game: *mut Game, path: *const c_char) -> bool {
    text(path).and_then(|path| std::fs::read(path).ok()).is_some_and(|data| (*game).load_state(&data).is_ok())
}
#[no_mangle]
pub unsafe extern "C" fn rcg_flush_save(game: *mut Game) -> bool { (*game).flush().is_ok() }
#[no_mangle]
pub unsafe extern "C" fn rcg_stats(game: *const Game, out: *mut Stats) {
    let (game, runner) = (&*game, &(*game).runner);
    *out = Stats { native: !game.interpret && runner.ready(), precompiled: runner.precompiled, cache_hit: runner.cache_hit,
        blocks: runner.block_count() as u32, native_runs: runner.native_blocks, interpreted: runner.fallback_steps, prepare_ms: runner.prepare_ms };
}

#[cfg(test)]
mod tests {
    use super::*;
    use gba_core::Bus;
    /// `b .` in ARM, with an SRAM library string so the game has a battery.
    fn rom() -> Vec<u8> {
        let mut rom = vec![0; 0x200];
        rom[..4].copy_from_slice(&0xeafffffeu32.to_le_bytes());
        rom[0x100..0x10a].copy_from_slice(b"SRAM_V113\0");
        rom
    }
    fn game(save: Option<PathBuf>) -> Game { let mut g = Game::open(rom(), save).unwrap(); g.interpret = true; g }

    #[test]
    fn battery_is_written_after_it_settles_and_survives_a_reset() {
        let path = std::env::temp_dir().join(format!("recomp-capi-{}.sav", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut g = game(Some(path.clone()));
        for _ in 0..SAVE_SETTLE + 5 { g.frame(0, false).unwrap(); }
        assert!(!path.exists(), "an untouched battery writes nothing");
        g.machine.bus.write8(0x0e00_0010, 0x5a);
        g.frame(0, false).unwrap();
        assert!(!path.exists());
        for _ in 0..SAVE_SETTLE + 1 { g.frame(0, false).unwrap(); }
        assert_eq!(std::fs::read(&path).unwrap()[0x10], 0x5a);
        g.reset();
        assert_eq!(g.machine.bus.save_data().unwrap()[0x10], 0x5a);
        drop(g);
        assert_eq!(game(Some(path.clone())).machine.bus.save_data().unwrap()[0x10], 0x5a);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn frame_start_runs_once_per_frame_and_hides_only_sprites() {
        extern "C" fn count(user: *mut c_void, memory: *const Memory) -> bool {
            unsafe { *(user as *mut u32) += 1; assert_eq!(*(*memory).oam.add(4), 1); }
            true
        }
        let mut g = game(None);
        let bus = &mut g.machine.bus;
        bus.write16(0x0400_0000, 0x1040);
        bus.write16(0x0500_0202, 0x001f);
        for i in 0..16 { bus.write16(0x0601_0020 + i * 2, 0x1111); }
        for i in 1..128 { bus.write16(0x0700_0000 + i * 8, 0x0200); }
        bus.write16(0x0700_0004, 1);
        g.frame(0, true).unwrap();
        g.frame(0, true).unwrap();
        assert_eq!(g.machine.bus.framebuffer[0], 0x1f);
        let mut calls = 0u32;
        unsafe { rcg_set_frame_start(&mut g, Some(count), &mut calls as *mut u32 as *mut c_void); }
        for _ in 0..3 { g.frame(0, true).unwrap(); }
        assert_eq!((calls, g.machine.bus.framebuffer[0]), (3, 0));
        unsafe { rcg_set_frame_start(&mut g, None, std::ptr::null_mut()); }
        g.frame(0, true).unwrap();
        assert_eq!(g.machine.bus.framebuffer[0], 0x1f);
    }
    #[test]
    fn errors_are_reported_and_cut_at_the_buffer() {
        let rom = std::ffi::CString::new("/does/not/exist.gba").unwrap();
        let options = Options { rom: rom.as_ptr(), save: std::ptr::null(), cache_dir: std::ptr::null(), precompiled: std::ptr::null(),
            seeds: std::ptr::null(), seed_count: 0, interpret: true, status: None, user: std::ptr::null_mut() };
        let mut error = [1 as c_char; 8];
        assert!(unsafe { rcg_open(&options, error.as_mut_ptr(), error.len()) }.is_null());
        assert_eq!(unsafe { CStr::from_ptr(error.as_ptr()) }.to_str().unwrap(), "/does/n");
    }
}
