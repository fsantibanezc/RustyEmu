use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RomMeta {
    pub favorite: bool,
    pub play_seconds: u64,
    pub last_played: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryMeta {
    pub entries: HashMap<String, RomMeta>,
}

impl LibraryMeta {
    pub fn config_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("retroemu").join("library.cfg");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".config")
                    .join("retroemu")
                    .join("library.cfg");
            }
        }
        PathBuf::from("library.cfg")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(path) {
            Ok(c) => Self::parse_from_str(&c),
            Err(_) => Self::default(),
        }
    }

    pub fn parse_from_str(content: &str) -> Self {
        let mut entries = HashMap::new();
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 4 {
                continue;
            }
            let key = parts[0].trim().to_string();
            let favorite = parts[1].trim().parse::<bool>().unwrap_or(false);
            let play_seconds = parts[2].trim().parse::<u64>().unwrap_or(0);
            let last_played = parts[3].trim().parse::<u64>().unwrap_or(0);
            entries.insert(
                key,
                RomMeta {
                    favorite,
                    play_seconds,
                    last_played,
                },
            );
        }
        Self { entries }
    }

    pub fn serialize(&self) -> String {
        let mut keys: Vec<&String> = self.entries.keys().collect();
        keys.sort();
        let mut out = String::from("# RustyEmu Library Metadata (key|favorite|play_seconds|last_played)\n");
        for k in keys {
            if let Some(m) = self.entries.get(k) {
                let clean_k = k.replace('|', "_");
                out.push_str(&format!(
                    "{}|{}|{}|{}\n",
                    clean_k, m.favorite, m.play_seconds, m.last_played
                ));
            }
        }
        out
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, self.serialize()).map_err(|e| e.to_string())
    }

    pub fn get(&self, key: &str) -> RomMeta {
        self.entries.get(key).cloned().unwrap_or_default()
    }

    pub fn toggle_favorite(&mut self, key: &str) -> bool {
        let entry = self.entries.entry(key.to_string()).or_default();
        entry.favorite = !entry.favorite;
        let fav = entry.favorite;
        let _ = self.save();
        fav
    }

    pub fn record_session(&mut self, key: &str, elapsed_secs: u64) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let entry = self.entries.entry(key.to_string()).or_default();
        entry.play_seconds = entry.play_seconds.saturating_add(elapsed_secs);
        entry.last_played = now;
        let _ = self.save();
    }
}

pub fn format_play_time(secs: u64) -> String {
    if secs == 0 {
        "NEVER".to_string()
    } else if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Loads an uncompressed 24-bit/32-bit BMP or P6 PPM cover image from `roms/covers/<stem>.{bmp,ppm}`
/// and downsamples it to `dst_w x dst_h` ARGB8888 pixels.
pub fn load_cover_art(
    roms_root: &Path,
    rom_stem: &str,
    dst_w: usize,
    dst_h: usize,
) -> Option<Vec<u32>> {
    let covers_dir = roms_root.join("covers");
    let bmp_path = covers_dir.join(format!("{rom_stem}.bmp"));
    if let Ok(data) = fs::read(&bmp_path) {
        if let Some(img) = decode_bmp(&data, dst_w, dst_h) {
            return Some(img);
        }
    }
    let ppm_path = covers_dir.join(format!("{rom_stem}.ppm"));
    if let Ok(data) = fs::read(&ppm_path) {
        if let Some(img) = decode_ppm(&data, dst_w, dst_h) {
            return Some(img);
        }
    }
    None
}

fn decode_bmp(data: &[u8], dst_w: usize, dst_h: usize) -> Option<Vec<u32>> {
    if data.len() < 54 || &data[0..2] != b"BM" {
        return None;
    }
    let pixel_offset = u32::from_le_bytes([data[10], data[11], data[12], data[13]]) as usize;
    let width = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
    let height = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    let bpp = u16::from_le_bytes([data[28], data[29]]) as usize;
    let compression = u32::from_le_bytes([data[30], data[31], data[32], data[33]]);
    if compression != 0 || width <= 0 || height == 0 || (bpp != 24 && bpp != 32) {
        return None;
    }
    let sw = width as usize;
    let sh = height.unsigned_abs() as usize;
    let top_down = height < 0;
    let bytes_per_px = bpp / 8;
    let row_stride = ((sw * bytes_per_px) + 3) & !3;
    if pixel_offset + row_stride * sh > data.len() {
        return None;
    }

    let mut out = vec![0u32; dst_w * dst_h];
    for dy in 0..dst_h {
        let sy_logical = (dy * sh) / dst_h;
        let sy = if top_down {
            sy_logical
        } else {
            sh - 1 - sy_logical
        };
        let row_start = pixel_offset + sy * row_stride;
        for dx in 0..dst_w {
            let sx = (dx * sw) / dst_w;
            let p = row_start + sx * bytes_per_px;
            let b = data[p] as u32;
            let g = data[p + 1] as u32;
            let r = data[p + 2] as u32;
            out[dy * dst_w + dx] = (r << 16) | (g << 8) | b;
        }
    }
    Some(out)
}

fn decode_ppm(data: &[u8], dst_w: usize, dst_h: usize) -> Option<Vec<u32>> {
    if !data.starts_with(b"P6") {
        return None;
    }
    let mut i = 2usize;
    let mut tokens = Vec::with_capacity(3);
    while tokens.len() < 3 && i < data.len() {
        while i < data.len() && data[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < data.len() && data[i] == b'#' {
            while i < data.len() && data[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < data.len() && !data[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            let tok = std::str::from_utf8(&data[start..i]).ok()?.parse::<usize>().ok()?;
            tokens.push(tok);
        }
    }
    if tokens.len() != 3 || i >= data.len() {
        return None;
    }
    // Single whitespace byte separates header from binary RGB payload
    i += 1;
    let (sw, sh, maxval) = (tokens[0], tokens[1], tokens[2]);
    if sw == 0 || sh == 0 || maxval == 0 || maxval > 255 || i + sw * sh * 3 > data.len() {
        return None;
    }
    let mut out = vec![0u32; dst_w * dst_h];
    for dy in 0..dst_h {
        let sy = (dy * sh) / dst_h;
        for dx in 0..dst_w {
            let sx = (dx * sw) / dst_w;
            let p = i + (sy * sw + sx) * 3;
            let r = data[p] as u32;
            let g = data[p + 1] as u32;
            let b = data[p + 2] as u32;
            out[dy * dst_w + dx] = (r << 16) | (g << 8) | b;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_meta_roundtrip() {
        let mut meta = LibraryMeta::default();
        meta.toggle_favorite("zelda.sfc");
        meta.record_session("zelda.sfc", 125);
        let text = meta.serialize();
        let parsed = LibraryMeta::parse_from_str(&text);
        let got = parsed.get("zelda.sfc");
        assert!(got.favorite);
        assert_eq!(got.play_seconds, 125);
        assert!(got.last_played > 0);
    }

    #[test]
    fn ppm_decode_scales_cleanly() {
        let mut ppm = b"P6\n2 2\n255\n".to_vec();
        ppm.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        let img = decode_ppm(&ppm, 4, 4).unwrap();
        assert_eq!(img.len(), 16);
        assert_eq!(img[0], 0x00FF_0000);
    }
}
