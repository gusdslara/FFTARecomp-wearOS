//! Finds code by running the game in the interpreter for a while on a separate machine: the
//! player's own game and save never advance.
use gba_core::Machine;
use std::{collections::{BTreeMap, BTreeSet}, hash::{DefaultHasher, Hash, Hasher}};

pub const DEVICE_FRAMES: u64 = 90;

/// Observed code addresses plus the RAM they were seen in.
pub struct Snapshot {
    pub seeds: BTreeSet<u32>,
    pub ewram: Vec<u8>,
    pub iwram: Vec<u8>,
}
impl Snapshot {
    pub fn view<'a>(&'a self, rom: &'a [u8]) -> recomp_core::analyze::View<'a> {
        recomp_core::analyze::View { rom, ewram: Some(&self.ewram), iwram: Some(&self.iwram), bios: None }
    }
}

fn ram<'a>(ewram: &'a [u8], iwram: &'a [u8], key: u32, len: u32) -> &'a [u8] {
    let (ram, at) = if key >> 24 == 3 { (iwram, key & 0x7ffe) } else { (ewram, key & 0x3fffe) };
    &ram[at as usize..(at as usize + len as usize).min(ram.len())]
}

/// Runs `frames` frames with the keys `script` gives (KEYINPUT, active low). RAM code is collected
/// with its bytes; code that later replaces it (overlays) opens another snapshot. The last snapshot
/// holds every ROM seed and the final memory.
pub fn run(machine: &Machine, known: &[u32], frames: u64, script: fn(u64) -> u16, status: &dyn Fn(String)) -> Vec<Snapshot> {
    let mut m = Machine::new(machine.bus.rom.clone());
    if let Some(save) = machine.bus.save_data() { m.bus.load_save_data(save); }
    let mut rom_seeds: BTreeSet<u32> = known.iter().copied().filter(|key| key >> 24 == 8).collect();
    rom_seeds.insert(0x0800_0000);
    let mut overlays: Vec<Overlay> = Vec::new();
    let mut seen = BTreeSet::new();
    // Straight runs of RAM code executed in this frame: entry -> length in bytes.
    let mut runs: BTreeMap<u32, u32> = BTreeMap::new();
    for frame in 0..frames {
        let before = m.bus.frames;
        m.bus.keys = script(frame);
        let (mut previous_end, mut entry) = (u32::MAX, 0);
        for _ in 0..crate::MAX_STEPS {
            let pc = m.cpu.regs[15];
            let thumb = m.cpu.thumb() as u32;
            let end = pc.wrapping_add(4 - 2 * thumb);
            if pc != previous_end {
                entry = pc | thumb;
                if pc >> 24 == 8 { rom_seeds.insert(entry); }
            }
            if matches!(pc >> 24, 2 | 3) {
                let len = runs.entry(entry).or_default();
                *len = (*len).max(end.wrapping_sub(entry & !1)).min(2048);
            }
            previous_end = end;
            m.step();
            if m.bus.frames != before { break; }
        }
        m.bus.audio_buf.clear();
        if frame % 300 == 0 { status(format!("Profiling game code: {frame}/{frames} frames")); }
        for (key, len) in std::mem::take(&mut runs) {
            let bytes = ram(&m.bus.ewram, &m.bus.iwram, key, len);
            let mut hash = DefaultHasher::new();
            bytes.hash(&mut hash);
            if !seen.insert((key, len, hash.finish())) { continue; }
            let room = overlays.len() < MAX_OVERLAYS;
            match overlays.iter_mut().find(|overlay| overlay.accepts(key, bytes)) {
                Some(overlay) => overlay.add(key, bytes),
                None if room => {
                    let mut overlay = Overlay::new(&m.bus.ewram, &m.bus.iwram);
                    overlay.add(key, bytes);
                    overlays.push(overlay);
                }
                None => {}
            }
        }
    }
    let mut last = Snapshot { seeds: rom_seeds, ewram: m.bus.ewram.clone(), iwram: m.bus.iwram.clone() };
    last.seeds.extend(overlays.iter().flat_map(|o| o.snapshot.seeds.iter().copied()));
    last.seeds.extend(known.iter().copied().filter(|key| matches!(key >> 24, 2 | 3)));
    overlays.into_iter().map(|overlay| overlay.snapshot).chain(std::iter::once(last)).collect()
}

/// More than any game keeps; self-modifying code would otherwise open one per frame.
const MAX_OVERLAYS: usize = 24;

struct Overlay {
    snapshot: Snapshot,
    /// Bytes that belong to code already collected, by region.
    owned: [Vec<bool>; 2],
}
impl Overlay {
    fn new(ewram: &[u8], iwram: &[u8]) -> Self {
        Self {
            owned: [vec![false; ewram.len()], vec![false; iwram.len()]],
            snapshot: Snapshot { seeds: BTreeSet::new(), ewram: ewram.to_vec(), iwram: iwram.to_vec() },
        }
    }
    fn place(key: u32) -> (usize, usize) {
        if key >> 24 == 3 { (1, (key & 0x7ffe) as usize) } else { (0, (key & 0x3fffe) as usize) }
    }
    /// True when this code does not overwrite other code collected here.
    fn accepts(&self, key: u32, bytes: &[u8]) -> bool {
        let (region, at) = Self::place(key);
        let ram = if region == 1 { &self.snapshot.iwram } else { &self.snapshot.ewram };
        bytes.iter().enumerate().all(|(i, byte)| !self.owned[region][at + i] || ram[at + i] == *byte)
    }
    fn add(&mut self, key: u32, bytes: &[u8]) {
        let (region, at) = Self::place(key);
        let ram = if region == 1 { &mut self.snapshot.iwram } else { &mut self.snapshot.ewram };
        ram[at..at + bytes.len()].copy_from_slice(bytes);
        self.owned[region][at..at + bytes.len()].fill(true);
        self.snapshot.seeds.insert(key);
    }
}

/// `T 08001234` / `A 03001000 [source]` lines (comments with #), as written by the Monkey Ball tools.
pub fn read_seeds(text: &str) -> Result<Vec<u32>, String> {
    text.lines().map(|line| line.split('#').next().unwrap().trim()).filter(|line| !line.is_empty()).map(|line| {
        let mut words = line.split_whitespace();
        let thumb = match words.next() { Some("T") => 1, Some("A") => 0, _ => return Err(format!("Bad seed: {line}")) };
        let address = words.next().ok_or_else(|| format!("Bad seed: {line}"))?;
        Ok(u32::from_str_radix(address, 16).map_err(|e| format!("{line}: {e}"))? | thumb)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_replaced_in_ram_goes_to_another_overlay() {
        let mut first = Overlay::new(&[0; 0x40000], &[0; 0x8000]);
        first.add(0x0300_0101, &[1, 2, 3, 4]);
        assert!(first.accepts(0x0300_0101, &[1, 2, 3, 4, 9, 9]), "a longer run of the same code");
        assert!(first.accepts(0x0300_0105, &[7, 7]), "neighbouring code");
        assert!(!first.accepts(0x0300_0103, &[8, 8]), "other code in the same place");
        assert!(first.accepts(0x0200_0101, &[8, 8]), "same offset, other memory");
    }
}
