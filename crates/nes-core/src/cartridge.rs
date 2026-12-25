use emu_common::EmuError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mirroring {
    Horizontal,
    Vertical,
    SingleScreenLower,
    SingleScreenUpper,
    FourScreen,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartridgeState {
    pub prg_ram: Vec<u8>,
    pub chr_ram: Vec<u8>,
    pub mirroring: Mirroring,
    pub mapper_state: MapperState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MapperState {
    Nrom,
    Mmc1 {
        shift: u8,
        control: u8,
        chr_bank0: u8,
        chr_bank1: u8,
        prg_bank: u8,
        last_write_cycle: u64,
    },
    UxRom {
        prg_bank: u8,
    },
    CnRom {
        chr_bank: u8,
    },
    Mmc3 {
        bank_select: u8,
        regs: [u8; 8],
        prg_ram_protect: u8,
        irq_latch: u8,
        irq_counter: u8,
        irq_reload: bool,
        irq_enabled: bool,
        irq_pending: bool,
        last_a12: bool,
        a12_low_cycles: u32,
    },
    AxRom {
        prg_bank: u8,
    },
    Mapper227 {
        latch: u16,
    },
}

pub struct Cartridge {
    pub prg_rom: Vec<u8>,
    pub chr_rom: Vec<u8>,
    pub chr_is_ram: bool,
    pub prg_ram: Vec<u8>,
    pub has_battery: bool,
    pub mapper_id: u16,
    pub initial_mirroring: Mirroring,
    pub mirroring: Mirroring,
    pub mapper: MapperState,
}

impl Cartridge {
    pub fn from_ines(data: &[u8]) -> Result<Self, EmuError> {
        if data.len() < 16 || &data[0..4] != b"NES\x1A" {
            return Err(EmuError::RomLoad("Invalid iNES header (missing NES\\x1A)".into()));
        }

        let prg_lsb = data[4] as usize;
        let chr_lsb = data[5] as usize;
        let flags6 = data[6];
        let flags7 = data[7];
        let is_nes2 = (flags7 & 0x0C) == 0x08;

        let mapper_id = if is_nes2 {
            ((flags6 >> 4) as u16) | ((flags7 & 0xF0) as u16) | (((data[8] & 0x0F) as u16) << 8)
        } else {
            ((flags6 >> 4) as u16) | ((flags7 & 0xF0) as u16)
        };

        let has_trainer = (flags6 & 0x04) != 0;
        let has_battery = (flags6 & 0x02) != 0;
        let mirroring = if (flags6 & 0x08) != 0 {
            Mirroring::FourScreen
        } else if (flags6 & 0x01) != 0 {
            Mirroring::Vertical
        } else {
            Mirroring::Horizontal
        };

        let prg_size = if is_nes2 && (data[9] & 0x0F) == 0x0F {
            return Err(EmuError::RomLoad("NES 2.0 exponent PRG size not supported".into()));
        } else if is_nes2 {
            (prg_lsb | (((data[9] & 0x0F) as usize) << 8)) * 16384
        } else {
            prg_lsb * 16384
        };

        let chr_size = if is_nes2 && (data[9] & 0xF0) == 0xF0 {
            return Err(EmuError::RomLoad("NES 2.0 exponent CHR size not supported".into()));
        } else if is_nes2 {
            (chr_lsb | (((data[9] & 0xF0) as usize) << 4)) * 8192
        } else {
            chr_lsb * 8192
        };

        let mut offset = 16 + if has_trainer { 512 } else { 0 };
        if data.len() < offset + prg_size + chr_size {
            return Err(EmuError::RomLoad("ROM file truncated".into()));
        }

        let prg_rom = data[offset..offset + prg_size].to_vec();
        offset += prg_size;

        let (chr_rom, chr_is_ram) = if chr_size == 0 {
            (vec![0u8; 8192], true)
        } else {
            (data[offset..offset + chr_size].to_vec(), false)
        };

        let prg_ram = vec![0u8; 8192];

        let mapper = match mapper_id {
            0 => MapperState::Nrom,
            1 => MapperState::Mmc1 {
                shift: 0x10,
                control: 0x0C,
                chr_bank0: 0,
                chr_bank1: 0,
                prg_bank: 0,
                last_write_cycle: 0,
            },
            2 => MapperState::UxRom { prg_bank: 0 },
            3 => MapperState::CnRom { chr_bank: 0 },
            4 => MapperState::Mmc3 {
                bank_select: 0,
                regs: [0; 8],
                prg_ram_protect: 0x80,
                irq_latch: 0,
                irq_counter: 0,
                irq_reload: false,
                irq_enabled: false,
                irq_pending: false,
                last_a12: false,
                a12_low_cycles: 0,
            },
            7 => MapperState::AxRom { prg_bank: 0 },
            227 => MapperState::Mapper227 { latch: 0 },
            _ => {
                return Err(EmuError::Unsupported(format!(
                    "NES mapper {mapper_id} is not supported yet (supported: 0, 1, 2, 3, 4, 7, 227)"
                )));
            }
        };

        let initial_mirroring = if mapper_id == 7 {
            Mirroring::SingleScreenLower
        } else {
            mirroring
        };

        Ok(Self {
            prg_rom,
            chr_rom,
            chr_is_ram,
            prg_ram,
            has_battery,
            mapper_id,
            initial_mirroring,
            mirroring: initial_mirroring,
            mapper,
        })
    }

    pub fn reset(&mut self) {
        self.mirroring = self.initial_mirroring;
        if let MapperState::Mapper227 { latch } = &mut self.mapper {
            *latch = 0;
        } else if let MapperState::Mmc3 { irq_pending, .. } = &mut self.mapper {
            *irq_pending = false;
        }
    }

    pub fn snapshot(&self) -> CartridgeState {
        CartridgeState {
            prg_ram: self.prg_ram.clone(),
            chr_ram: if self.chr_is_ram {
                self.chr_rom.clone()
            } else {
                Vec::new()
            },
            mirroring: self.mirroring,
            mapper_state: self.mapper.clone(),
        }
    }

    pub fn restore(&mut self, state: &CartridgeState) {
        if self.prg_ram.len() == state.prg_ram.len() {
            self.prg_ram.copy_from_slice(&state.prg_ram);
        }
        if self.chr_is_ram && self.chr_rom.len() == state.chr_ram.len() {
            self.chr_rom.copy_from_slice(&state.chr_ram);
        }
        self.mirroring = state.mirroring;
        self.mapper = state.mapper_state.clone();
    }

    pub fn irq_pending(&self) -> bool {
        match &self.mapper {
            MapperState::Mmc3 { irq_pending, .. } => *irq_pending,
            _ => false,
        }
    }

    pub fn tick_ppu_cycle(&mut self) {
        if let MapperState::Mmc3 {
            last_a12,
            a12_low_cycles,
            ..
        } = &mut self.mapper
        {
            if !*last_a12 {
                *a12_low_cycles = a12_low_cycles.saturating_add(1);
            }
        }
    }

    fn observe_ppu_addr(&mut self, addr: u16) {
        if let MapperState::Mmc3 {
            last_a12,
            a12_low_cycles,
            irq_counter,
            irq_latch,
            irq_reload,
            irq_enabled,
            irq_pending,
            ..
        } = &mut self.mapper
        {
            let a12 = (addr & 0x1000) != 0;
            if a12 && !*last_a12 && *a12_low_cycles >= 8 {
                if *irq_counter == 0 || *irq_reload {
                    *irq_counter = *irq_latch;
                    *irq_reload = false;
                } else {
                    *irq_counter -= 1;
                }
                if *irq_counter == 0 && *irq_enabled {
                    *irq_pending = true;
                }
            }
            if a12 {
                *a12_low_cycles = 0;
            }
            *last_a12 = a12;
        }
    }

    pub fn cpu_read(&self, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => {
                if let MapperState::Mmc3 { prg_ram_protect, .. } = self.mapper {
                    if (prg_ram_protect & 0x80) == 0 {
                        return Some(0);
                    }
                }
                let idx = (addr as usize - 0x6000) % self.prg_ram.len();
                Some(self.prg_ram[idx])
            }
            0x8000..=0xFFFF => {
                let prg_len = self.prg_rom.len();
                let mapped = match &self.mapper {
                    MapperState::Nrom => (addr as usize - 0x8000) % prg_len,
                    MapperState::Mmc1 {
                        control, prg_bank, ..
                    } => {
                        let mode = (control >> 2) & 0x03;
                        let bank = (*prg_bank & 0x0F) as usize;
                        let num_16k = (prg_len / 16384).max(1);
                        match mode {
                            0 | 1 => {
                                let bank32 = (bank >> 1) % (num_16k / 2).max(1);
                                bank32 * 32768 + (addr as usize - 0x8000)
                            }
                            2 => {
                                if addr < 0xC000 {
                                    addr as usize - 0x8000
                                } else {
                                    (bank % num_16k) * 16384 + (addr as usize - 0xC000)
                                }
                            }
                            _ => {
                                if addr < 0xC000 {
                                    (bank % num_16k) * 16384 + (addr as usize - 0x8000)
                                } else {
                                    (num_16k - 1) * 16384 + (addr as usize - 0xC000)
                                }
                            }
                        }
                    }
                    MapperState::UxRom { prg_bank } => {
                        let num_16k = (prg_len / 16384).max(1);
                        if addr < 0xC000 {
                            ((*prg_bank as usize) % num_16k) * 16384 + (addr as usize - 0x8000)
                        } else {
                            (num_16k - 1) * 16384 + (addr as usize - 0xC000)
                        }
                    }
                    MapperState::CnRom { .. } => (addr as usize - 0x8000) % prg_len,
                    MapperState::Mmc3 {
                        bank_select, regs, ..
                    } => {
                        let num_8k = (prg_len / 8192).max(1);
                        let prg_mode = (bank_select & 0x40) != 0;
                        let slot = ((addr - 0x8000) >> 13) as usize;
                        let bank = match (prg_mode, slot) {
                            (false, 0) => regs[6] as usize & 0x3F,
                            (false, 1) => regs[7] as usize & 0x3F,
                            (false, 2) => num_8k.saturating_sub(2),
                            (false, _) => num_8k.saturating_sub(1),
                            (true, 0) => num_8k.saturating_sub(2),
                            (true, 1) => regs[7] as usize & 0x3F,
                            (true, 2) => regs[6] as usize & 0x3F,
                            (true, _) => num_8k.saturating_sub(1),
                        } % num_8k;
                        bank * 8192 + ((addr as usize) & 0x1FFF)
                    }
                    MapperState::AxRom { prg_bank } => {
                        let num_32k = (prg_len / 32768).max(1);
                        ((*prg_bank as usize) % num_32k) * 32768 + (addr as usize - 0x8000)
                    }
                    MapperState::Mapper227 { latch } => {
                        let num_16k = (prg_len / 16384).max(1);
                        let s = (*latch & 0x0001) != 0;
                        let o = (*latch & 0x0080) != 0;
                        let l = (*latch & 0x0200) != 0;
                        let p = (((*latch >> 2) & 0x1F) | ((*latch >> 3) & 0x20)) as usize;
                        let bank = if addr < 0xC000 {
                            if s { p & !1 } else { p }
                        } else if o {
                            if s { p | 1 } else { p }
                        } else if l {
                            p | 0x07
                        } else {
                            p & 0x38
                        };
                        (bank % num_16k) * 16384 + ((addr as usize) & 0x3FFF)
                    }
                };
                Some(self.prg_rom[mapped % prg_len])
            }
            _ => None,
        }
    }

    pub fn cpu_write(&mut self, addr: u16, val: u8, cpu_cycle: u64) {
        match addr {
            0x6000..=0x7FFF => {
                if let MapperState::Mmc3 { prg_ram_protect, .. } = self.mapper {
                    if (prg_ram_protect & 0x80) == 0 || (prg_ram_protect & 0x40) != 0 {
                        return;
                    }
                }
                let idx = (addr as usize - 0x6000) % self.prg_ram.len();
                self.prg_ram[idx] = val;
            }
            0x8000..=0xFFFF => match &mut self.mapper {
                MapperState::Nrom => {}
                MapperState::Mmc1 {
                    shift,
                    control,
                    chr_bank0,
                    chr_bank1,
                    prg_bank,
                    last_write_cycle,
                } => {
                    if (val & 0x80) != 0 {
                        *shift = 0x10;
                        *control |= 0x0C;
                        self.mirroring = match *control & 0x03 {
                            0 => Mirroring::SingleScreenLower,
                            1 => Mirroring::SingleScreenUpper,
                            2 => Mirroring::Vertical,
                            _ => Mirroring::Horizontal,
                        };
                    } else if cpu_cycle != *last_write_cycle + 1 {
                        let complete = (*shift & 1) != 0;
                        *shift = (*shift >> 1) | ((val & 1) << 4);
                        if complete {
                            let reg = *shift & 0x1F;
                            match addr {
                                0x8000..=0x9FFF => {
                                    *control = reg;
                                    self.mirroring = match reg & 0x03 {
                                        0 => Mirroring::SingleScreenLower,
                                        1 => Mirroring::SingleScreenUpper,
                                        2 => Mirroring::Vertical,
                                        _ => Mirroring::Horizontal,
                                    };
                                }
                                0xA000..=0xBFFF => *chr_bank0 = reg,
                                0xC000..=0xDFFF => *chr_bank1 = reg,
                                0xE000..=0xFFFF => *prg_bank = reg,
                                _ => {}
                            }
                            *shift = 0x10;
                        }
                    }
                    *last_write_cycle = cpu_cycle;
                }
                MapperState::UxRom { prg_bank } => {
                    *prg_bank = val & 0x0F;
                }
                MapperState::CnRom { chr_bank } => {
                    *chr_bank = val & 0x03;
                }
                MapperState::Mmc3 {
                    bank_select,
                    regs,
                    prg_ram_protect,
                    irq_latch,
                    irq_reload,
                    irq_enabled,
                    irq_pending,
                    ..
                } => {
                    let even = (addr & 1) == 0;
                    match (addr, even) {
                        (0x8000..=0x9FFF, true) => *bank_select = val,
                        (0x8000..=0x9FFF, false) => {
                            let r = (*bank_select & 0x07) as usize;
                            regs[r] = val;
                        }
                        (0xA000..=0xBFFF, true) => {
                            if self.mirroring != Mirroring::FourScreen {
                                self.mirroring = if (val & 1) != 0 {
                                    Mirroring::Horizontal
                                } else {
                                    Mirroring::Vertical
                                };
                            }
                        }
                        (0xA000..=0xBFFF, false) => *prg_ram_protect = val,
                        (0xC000..=0xDFFF, true) => *irq_latch = val,
                        (0xC000..=0xDFFF, false) => *irq_reload = true,
                        (0xE000..=0xFFFF, true) => {
                            *irq_enabled = false;
                            *irq_pending = false;
                        }
                        (0xE000..=0xFFFF, false) => *irq_enabled = true,
                        _ => {}
                    }
                }
                MapperState::AxRom { prg_bank } => {
                    *prg_bank = val & 0x07;
                    self.mirroring = if (val & 0x10) != 0 {
                        Mirroring::SingleScreenUpper
                    } else {
                        Mirroring::SingleScreenLower
                    };
                }
                MapperState::Mapper227 { latch } => {
                    *latch = addr;
                    self.mirroring = if (addr & 0x0002) != 0 {
                        Mirroring::Horizontal
                    } else {
                        Mirroring::Vertical
                    };
                }
            },
            _ => {}
        }
    }

    pub fn ppu_read(&mut self, addr: u16) -> u8 {
        self.observe_ppu_addr(addr);
        let idx = self.map_chr_addr(addr);
        self.chr_rom[idx % self.chr_rom.len()]
    }

    pub fn ppu_write(&mut self, addr: u16, val: u8) {
        self.observe_ppu_addr(addr);
        if let MapperState::Mapper227 { latch } = self.mapper {
            if (latch & 0x0080) != 0 {
                return;
            }
        }
        if self.chr_is_ram {
            let idx = self.map_chr_addr(addr);
            let len = self.chr_rom.len();
            self.chr_rom[idx % len] = val;
        }
    }

    fn map_chr_addr(&self, addr: u16) -> usize {
        let a = (addr as usize) & 0x1FFF;
        let chr_len = self.chr_rom.len().max(1);
        match &self.mapper {
            MapperState::Nrom
            | MapperState::UxRom { .. }
            | MapperState::AxRom { .. }
            | MapperState::Mapper227 { .. } => a % chr_len,
            MapperState::CnRom { chr_bank } => {
                ((*chr_bank as usize) * 8192 + a) % chr_len
            }
            MapperState::Mmc1 {
                control,
                chr_bank0,
                chr_bank1,
                ..
            } => {
                if (control & 0x10) == 0 {
                    let bank8 = ((*chr_bank0 as usize) >> 1) * 8192;
                    (bank8 + a) % chr_len
                } else if a < 0x1000 {
                    ((*chr_bank0 as usize) * 4096 + a) % chr_len
                } else {
                    ((*chr_bank1 as usize) * 4096 + (a - 0x1000)) % chr_len
                }
            }
            MapperState::Mmc3 {
                bank_select, regs, ..
            } => {
                let chr_a12_inv = (bank_select & 0x80) != 0;
                let addr_x = if chr_a12_inv { a ^ 0x1000 } else { a };
                let bank_1k = match addr_x >> 10 {
                    0 => (regs[0] & 0xFE) as usize,
                    1 => (regs[0] | 0x01) as usize,
                    2 => (regs[1] & 0xFE) as usize,
                    3 => (regs[1] | 0x01) as usize,
                    4 => regs[2] as usize,
                    5 => regs[3] as usize,
                    6 => regs[4] as usize,
                    _ => regs[5] as usize,
                };
                (bank_1k * 1024 + (addr_x & 0x03FF)) % chr_len
            }
        }
    }
}

