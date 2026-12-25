use emu_common::EmuError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingMode {
    LoRom,
    HiRom,
    ExHiRom,
}

pub struct Cartridge {
    pub rom: Vec<u8>,
    pub sram: Vec<u8>,
    pub mapping: MappingMode,
    pub fast_rom: bool,
    pub has_battery: bool,
    pub has_superfx: bool,
    pub expansion_ram_size: usize,
}

impl Cartridge {
    pub fn from_bytes(raw: &[u8]) -> Result<Self, EmuError> {
        let data = if raw.len() % 1024 == 512 && raw.len() > 512 {
            &raw[512..]
        } else {
            raw
        };

        if data.len() < 0x8000 {
            return Err(EmuError::RomLoad("SNES ROM too small (< 32KB)".into()));
        }

        let mapping = detect_mapping(data);
        let header_off = match mapping {
            MappingMode::LoRom => 0x7FC0,
            MappingMode::HiRom => 0xFFC0,
            MappingMode::ExHiRom => 0x40FFC0,
        };

        let (fast_rom, sram_size, has_battery, has_superfx, expansion_ram_size) = if header_off + 32 <= data.len() {
            let map_byte = data[header_off + 0x15];
            let rom_type = data[header_off + 0x16];
            let sram_code = data[header_off + 0x18];
            let fast = (map_byte & 0x10) != 0;
            let sfx = matches!(rom_type, 0x13..=0x1A);
            let sram = if sram_code == 0 || sram_code > 12 {
                0
            } else {
                1024usize << sram_code
            };
            let exp_ram = if sfx {
                let exp_code = if header_off >= 3 && data[header_off - 3] <= 12 {
                    data[header_off - 3]
                } else {
                    0
                };
                if exp_code == 0 {
                    64 * 1024
                } else {
                    (1024usize << exp_code).max(64 * 1024)
                }
            } else {
                0
            };
            let battery = matches!(rom_type, 0x02 | 0x05 | 0x06 | 0x15 | 0x16 | 0x1A | 0x25 | 0x35);
            (fast, sram, battery, sfx, exp_ram)
        } else {
            (false, 0, false, false, 0)
        };

        Ok(Self {
            rom: data.to_vec(),
            sram: vec![0u8; sram_size],
            mapping,
            fast_rom,
            has_battery,
            has_superfx: has_superfx,
            expansion_ram_size,
        })
    }

    pub fn read_rom(&self, bank: u8, addr: u16) -> u8 {
        if self.has_superfx && ((0x40..=0x5F).contains(&bank) || (0xC0..=0xDF).contains(&bank)) {
            let off = ((bank & 0x3F) as usize) * 0x10000 + (addr as usize);
            return if self.rom.is_empty() { 0 } else { self.rom[off % self.rom.len()] };
        }
        let offset = match self.mapping {
            MappingMode::LoRom => {
                let b = (bank & 0x7F) as usize;
                (b * 0x8000) | ((addr as usize) & 0x7FFF)
            }
            MappingMode::HiRom => {
                let b = (bank & 0x3F) as usize;
                (b * 0x10000) | (addr as usize)
            }
            MappingMode::ExHiRom => {
                let b = if bank < 0x80 {
                    (bank & 0x3F) as usize + 0x40
                } else {
                    (bank & 0x3F) as usize
                };
                (b * 0x10000) | (addr as usize)
            }
        };
        if self.rom.is_empty() {
            0
        } else {
            self.rom[offset % self.rom.len()]
        }
    }

    pub fn read_sram(&self, bank: u8, addr: u16) -> Option<u8> {
        if self.sram.is_empty() {
            return None;
        }
        let idx = self.map_sram_addr(bank, addr)?;
        Some(self.sram[idx % self.sram.len()])
    }

    pub fn write_sram(&mut self, bank: u8, addr: u16, val: u8) -> bool {
        if self.sram.is_empty() {
            return false;
        }
        if let Some(idx) = self.map_sram_addr(bank, addr) {
            let len = self.sram.len();
            self.sram[idx % len] = val;
            true
        } else {
            false
        }
    }

    fn map_sram_addr(&self, bank: u8, addr: u16) -> Option<usize> {
        match self.mapping {
            MappingMode::LoRom => {
                let b = bank & 0x7F;
                if (0x70..=0x7D).contains(&b) && addr < 0x8000 {
                    Some(((b - 0x70) as usize) * 0x8000 + (addr as usize))
                } else {
                    None
                }
            }
            MappingMode::HiRom | MappingMode::ExHiRom => {
                let b = bank & 0x7F;
                if (0x20..=0x3F).contains(&b) && (0x6000..=0x7FFF).contains(&addr) {
                    Some(((b - 0x20) as usize) * 0x2000 + (addr as usize - 0x6000))
                } else {
                    None
                }
            }
        }
    }
}

fn score_header(data: &[u8], offset: usize, expected_hi: bool) -> i32 {
    if offset + 0x40 > data.len() {
        return -100;
    }
    let mut score = 0;
    let map_mode = data[offset + 0x15] & 0x0F;
    if expected_hi && (map_mode == 1 || map_mode == 5) {
        score += 4;
    } else if !expected_hi && map_mode == 0 {
        score += 4;
    }
    let comp = u16::from_le_bytes([data[offset + 0x1C], data[offset + 0x1D]]);
    let csum = u16::from_le_bytes([data[offset + 0x1E], data[offset + 0x1F]]);
    if (comp ^ csum) == 0xFFFF {
        score += 8;
    }
    let reset = u16::from_le_bytes([data[offset + 0x3C], data[offset + 0x3D]]);
    if reset >= 0x8000 {
        score += 2;
    }
    score
}

fn detect_mapping(data: &[u8]) -> MappingMode {
    let lo = score_header(data, 0x7FC0, false);
    let hi = score_header(data, 0xFFC0, true);
    let ex = if data.len() > 0x40FFFF {
        score_header(data, 0x40FFC0, true)
    } else {
        -100
    };
    if ex >= hi && ex > lo {
        MappingMode::ExHiRom
    } else if hi > lo {
        MappingMode::HiRom
    } else {
        MappingMode::LoRom
    }
}

