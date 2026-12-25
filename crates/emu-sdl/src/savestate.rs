use std::fs;
use std::path::{Path, PathBuf};

use emu_common::Console;

pub const NUM_SLOTS: usize = 10;
pub const THUMB_W: usize = 64;
pub const THUMB_H: usize = 56;

pub fn state_slot_path(rom_path: &Path, slot: usize) -> PathBuf {
    rom_path.with_extension(format!("state{}", slot % NUM_SLOTS))
}

pub fn thumb_slot_path(rom_path: &Path, slot: usize) -> PathBuf {
    rom_path.with_extension(format!("thumb{}", slot % NUM_SLOTS))
}

pub fn slot_exists(rom_path: &Path, slot: usize) -> bool {
    let slot = slot % NUM_SLOTS;
    state_slot_path(rom_path, slot).exists()
        || (slot == 0 && rom_path.with_extension("state").exists())
}

pub fn any_slot_exists(rom_path: &Path) -> bool {
    (0..NUM_SLOTS).any(|s| slot_exists(rom_path, s))
}

pub fn first_occupied_slot(rom_path: &Path) -> Option<usize> {
    (0..NUM_SLOTS).find(|&s| slot_exists(rom_path, s))
}

pub fn downsample_thumbnail(fb: &[u32], src_w: usize, src_h: usize) -> Vec<u32> {
    let mut out = vec![0u32; THUMB_W * THUMB_H];
    if src_w == 0 || src_h == 0 || fb.len() < src_w * src_h {
        return out;
    }
    for ty in 0..THUMB_H {
        let sy = (ty * src_h) / THUMB_H;
        for tx in 0..THUMB_W {
            let sx = (tx * src_w) / THUMB_W;
            out[ty * THUMB_W + tx] = fb[sy * src_w + sx];
        }
    }
    out
}

pub fn save_to_slot<C: Console>(console: &C, rom_path: &Path, slot: usize) -> Result<(), String> {
    let slot = slot % NUM_SLOTS;
    let bytes = console.save_state().map_err(|e| e.to_string())?;
    let sp = state_slot_path(rom_path, slot);
    fs::write(&sp, bytes).map_err(|e| e.to_string())?;

    let thumb = downsample_thumbnail(
        console.frame_buffer(),
        console.screen_width(),
        console.screen_height(),
    );
    let mut thumb_bytes = Vec::with_capacity(thumb.len() * 4);
    for px in thumb {
        thumb_bytes.extend_from_slice(&px.to_le_bytes());
    }
    let _ = fs::write(thumb_slot_path(rom_path, slot), thumb_bytes);
    Ok(())
}

pub fn load_from_slot<C: Console>(
    console: &mut C,
    rom_path: &Path,
    slot: usize,
) -> Result<(), String> {
    let slot = slot % NUM_SLOTS;
    let sp = state_slot_path(rom_path, slot);
    let bytes = if sp.exists() {
        fs::read(&sp).map_err(|e| e.to_string())?
    } else if slot == 0 {
        let legacy = rom_path.with_extension("state");
        fs::read(&legacy).map_err(|e| e.to_string())?
    } else {
        return Err("No save state in slot".to_string());
    };
    console.load_state(&bytes).map_err(|e| e.to_string())
}

pub fn load_thumbnail(rom_path: &Path, slot: usize) -> Option<Vec<u32>> {
    let tp = thumb_slot_path(rom_path, slot % NUM_SLOTS);
    let data = fs::read(tp).ok()?;
    let expected = THUMB_W * THUMB_H * 4;
    if data.len() != expected {
        return None;
    }
    let mut out = Vec::with_capacity(THUMB_W * THUMB_H);
    for chunk in data.chunks_exact(4) {
        out.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_produces_exact_dimensions() {
        let fb = vec![0x00112233u32; 256 * 224];
        let thumb = downsample_thumbnail(&fb, 256, 224);
        assert_eq!(thumb.len(), THUMB_W * THUMB_H);
        assert!(thumb.iter().all(|&p| p == 0x00112233));
    }
}
