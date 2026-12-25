use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct SuperFx {
    pub r: [u16; 16],
    pub sfr: u16,
    pub pbr: u8,
    pub rombr: u8,
    pub rambr: u8,
    pub bramr: u8,
    pub cfgr: u8,
    pub scbr: u8,
    pub clsr: u8,
    pub scmr: u8,
    pub cbr: u16,

    sreg: usize,
    dreg: usize,
    color: u8,
    cmode: u8,
    rom_buf: u8,
    r14_dirty: bool,
    rom_wait: u8,
    last_ram_addr: u16,
    pipeline: u8,
    pipeline_valid: bool,

    pub ram: Vec<u8>,
    pub cache: Vec<u8>,
    cache_valid: u32,

    // 8-pixel primary plot cache
    plot_x: u16,
    plot_y: u8,
    plot_valid: [bool; 8],
    plot_pix: [u8; 8],

    cycle_accum: i32,
}

impl Default for SuperFx {
    fn default() -> Self {
        Self::new(0x20000)
    }
}

impl SuperFx {
    pub fn new(ram_size: usize) -> Self {
        Self {
            r: [0; 16],
            sfr: 0,
            pbr: 0,
            rombr: 0,
            rambr: 0,
            bramr: 0,
            cfgr: 0,
            scbr: 0,
            clsr: 0,
            scmr: 0,
            cbr: 0,
            sreg: 0,
            dreg: 0,
            color: 0,
            cmode: 0,
            rom_buf: 0,
            r14_dirty: false,
            rom_wait: 0,
            last_ram_addr: 0,
            pipeline: 0x01,
            pipeline_valid: false,
            ram: vec![0; ram_size.max(0x10000)],
            cache: vec![0; 512],
            cache_valid: 0,
            plot_x: 0xFFFF,
            plot_y: 0,
            plot_valid: [false; 8],
            plot_pix: [0; 8],
            cycle_accum: 0,
        }
    }

    pub fn reset(&mut self) {
        self.r = [0; 16];
        self.sfr = 0;
        self.pbr = 0;
        self.rombr = 0;
        self.rambr = 0;
        self.bramr = 0;
        self.cfgr = 0;
        self.scbr = 0;
        self.clsr = 0;
        self.scmr = 0;
        self.cbr = 0;
        self.sreg = 0;
        self.dreg = 0;
        self.color = 0;
        self.cmode = 0;
        self.rom_buf = 0;
        self.r14_dirty = false;
        self.rom_wait = 0;
        self.last_ram_addr = 0;
        self.pipeline = 0x01;
        self.pipeline_valid = false;
        self.cache.fill(0);
        self.cache_valid = 0;
        self.plot_x = 0xFFFF;
        self.plot_y = 0;
        self.plot_valid = [false; 8];
        self.plot_pix = [0; 8];
        self.cycle_accum = 0;
    }

    pub fn irq_active(&self) -> bool {
        (self.sfr & 0x8000) != 0 && (self.cfgr & 0x80) == 0
    }

    pub fn is_running(&self) -> bool {
        (self.sfr & 0x0020) != 0
    }

    pub fn read_reg(&mut self, addr: u16) -> u8 {
        match addr {
            0x3000..=0x301F => {
                let idx = ((addr - 0x3000) >> 1) as usize;
                let v = self.read_reg_src(idx);
                if (addr & 1) == 0 {
                    v as u8
                } else {
                    (v >> 8) as u8
                }
            }
            0x3030 => self.sfr as u8,
            0x3031 => {
                let v = (self.sfr >> 8) as u8;
                self.sfr &= !0x8000;
                v
            }
            0x3033 => self.bramr,
            0x3034 => self.pbr,
            0x3036 => self.rombr,
            0x3037 => self.cfgr,
            0x3038 => self.scbr,
            0x3039 => self.clsr,
            0x303A => self.scmr,
            0x303B => 0x04, // GSU-2
            0x303C => self.rambr,
            0x303E => self.cbr as u8,
            0x303F => (self.cbr >> 8) as u8,
            0x3100..=0x32FF => {
                if self.is_running() {
                    0
                } else {
                    self.cache[(addr - 0x3100) as usize]
                }
            }
            _ => 0,
        }
    }

    pub fn write_reg(&mut self, addr: u16, val: u8) {
        match addr {
            0x3000..=0x301F => {
                let idx = ((addr - 0x3000) >> 1) as usize;
                if (addr & 1) == 0 {
                    self.r[idx] = (self.r[idx] & 0xFF00) | (val as u16);
                } else {
                    self.r[idx] = (self.r[idx] & 0x00FF) | ((val as u16) << 8);
                    if idx == 14 {
                        self.r14_dirty = true;
                        self.rom_wait = 5;
                    } else if idx == 15 {
                        self.sfr |= 0x0020; // Start GSU on R15 high-byte write
                        self.pipeline_valid = false;
                    }
                }
            }
            0x3030 => {
                let old_g = (self.sfr & 0x0020) != 0;
                self.sfr = (self.sfr & 0xFF00) | (val as u16);
                if !old_g && (self.sfr & 0x0020) != 0 {
                    self.pipeline_valid = false;
                }
                if old_g && (self.sfr & 0x0020) == 0 {
                    self.flush_plot_cache();
                }
            }
            0x3031 => {} // SFR high byte is read-only on GSU-2
            0x3033 => self.bramr = val,
            0x3034 => self.pbr = val,
            0x3036 => self.rombr = val,
            0x3037 => self.cfgr = val,
            0x3038 => {
                self.flush_plot_cache();
                self.scbr = val;
            }
            0x3039 => self.clsr = val,
            0x303A => {
                self.flush_plot_cache();
                self.scmr = val;
            }
            0x303C => self.rambr = val & 1,
            0x303E => self.cbr = (self.cbr & 0xFF00) | (val as u16),
            0x303F => self.cbr = (self.cbr & 0x00FF) | ((val as u16) << 8),
            0x3100..=0x32FF => {
                if !self.is_running() {
                    let off = (addr - 0x3100) as usize;
                    self.cache[off] = val;
                    self.cache_valid |= 1u32 << (off >> 4);
                }
            }
            _ => {}
        }
    }

    #[inline]
    fn read_rom_byte(rom: &[u8], bank: u8, addr: u16) -> u8 {
        if rom.is_empty() {
            return 0;
        }
        let off = if bank < 0x40 || (0x80..0xC0).contains(&bank) {
            ((bank & 0x3F) as usize) * 0x8000 + ((addr as usize) & 0x7FFF)
        } else {
            ((bank & 0x3F) as usize) * 0x10000 + (addr as usize)
        };
        rom[off % rom.len()]
    }

    #[inline]
    fn read_prog_raw(&self, rom: &[u8], pc: u16) -> u8 {
        let bank = self.pbr;
        if bank <= 0x5F || (0x80..=0xDF).contains(&bank) {
            Self::read_rom_byte(rom, bank, pc)
        } else if (0x70..=0x71).contains(&bank) {
            let idx = (((bank - 0x70) as usize) << 16) | (pc as usize);
            self.ram[idx % self.ram.len()]
        } else {
            0
        }
    }

    #[inline]
    fn read_prog(&mut self, rom: &[u8], pc: u16) -> u8 {
        let off = pc.wrapping_sub(self.cbr) as usize;
        if off < 512 {
            let line = off >> 4;
            if (self.cache_valid & (1u32 << line)) == 0 {
                let base = self.cbr.wrapping_add((line << 4) as u16);
                for i in 0..16 {
                    self.cache[(line << 4) + i] = self.read_prog_raw(rom, base.wrapping_add(i as u16));
                }
                self.cache_valid |= 1u32 << line;
            }
            return self.cache[off];
        }
        self.read_prog_raw(rom, pc)
    }

    #[inline]
    fn fetch(&mut self, rom: &[u8]) -> u8 {
        if !self.pipeline_valid {
            self.pipeline = self.read_prog(rom, self.r[15]);
            self.r[15] = self.r[15].wrapping_add(1);
            self.pipeline_valid = true;
        }
        let v = self.pipeline;
        self.pipeline = self.read_prog(rom, self.r[15]);
        self.r[15] = self.r[15].wrapping_add(1);
        v
    }

    #[inline]
    fn read_ram_byte(&self, bank: u8, addr: u16) -> u8 {
        let idx = (((bank & 1) as usize) << 16) | (addr as usize);
        self.ram[idx % self.ram.len()]
    }

    #[inline]
    fn write_ram_byte(&mut self, bank: u8, addr: u16, val: u8) {
        let len = self.ram.len();
        let idx = (((bank & 1) as usize) << 16) | (addr as usize);
        self.ram[idx % len] = val;
    }

    #[inline]
    fn set_s(&mut self, v: u16) {
        if (v & 0x8000) != 0 { self.sfr |= 0x0008; } else { self.sfr &= !0x0008; }
    }
    #[inline]
    fn set_z(&mut self, v: u16) {
        if v == 0 { self.sfr |= 0x0002; } else { self.sfr &= !0x0002; }
    }
    #[inline]
    fn set_c(&mut self, c: bool) {
        if c { self.sfr |= 0x0004; } else { self.sfr &= !0x0004; }
    }
    #[inline]
    fn set_ov(&mut self, ov: bool) {
        if ov { self.sfr |= 0x0010; } else { self.sfr &= !0x0010; }
    }
    #[inline]
    fn set_sz(&mut self, v: u16) -> u16 {
        self.set_s(v);
        self.set_z(v);
        v
    }

    #[inline]
    fn alt1(&self) -> bool { (self.sfr & 0x0100) != 0 }
    #[inline]
    fn alt2(&self) -> bool { (self.sfr & 0x0200) != 0 }
    #[inline]
    fn clear_prefix(&mut self) {
        self.sfr &= !0x1300;
        self.sreg = 0;
        self.dreg = 0;
    }

    #[inline]
    fn read_reg_src(&self, idx: usize) -> u16 {
        if idx == 15 && self.pipeline_valid {
            self.r[15].wrapping_sub(1)
        } else {
            self.r[idx]
        }
    }

    fn write_reg_dest(&mut self, idx: usize, val: u16, rom: &[u8]) {
        self.r[idx] = val;
        if idx == 14 {
            self.rom_buf = Self::read_rom_byte(rom, self.rombr, val);
            self.r14_dirty = true;
            self.rom_wait = 5;
        }
    }

    fn tile_addr(&self, x_tile: usize, y_tile: usize, bpp: usize) -> usize {
        let ht = ((self.scmr >> 2) & 1) | ((self.scmr >> 4) & 2);
        let obj = (self.cmode & 0x10) != 0 || ht == 3;
        let tile_num = if obj {
            let tx = x_tile & 15;
            let ty = y_tile & 15;
            let q = ((y_tile >> 4) & 1) * 2 + ((x_tile >> 4) & 1);
            q * 256 + ty * 16 + tx
        } else {
            let h_tiles = match ht {
                0 => 16,
                1 => 20,
                _ => 24,
            };
            x_tile * h_tiles + y_tile
        };
        let bytes_per_tile = match bpp {
            2 => 16,
            4 => 32,
            _ => 64,
        };
        ((self.scbr as usize) * 1024 + tile_num * bytes_per_tile) % self.ram.len()
    }

    fn flush_plot_cache(&mut self) {
        if !self.plot_valid.iter().any(|&v| v) {
            return;
        }
        let bpp = match self.scmr & 0x03 {
            0 => 2,
            1 => 4,
            _ => 8,
        };
        let x_tile = (self.plot_x as usize) >> 3;
        let y_tile = (self.plot_y as usize) >> 3;
        let py = (self.plot_y as usize) & 7;
        let base = self.tile_addr(x_tile, y_tile, bpp);
        let len = self.ram.len();

        for px in 0..8 {
            if !self.plot_valid[px] {
                continue;
            }
            let c = self.plot_pix[px];
            let bit = 7 - px;
            let mask = !(1u8 << bit);
            for plane in 0..(bpp / 2) {
                let off = (base + plane * 16 + py * 2) % len;
                let off1 = (off + 1) % len;
                let b0 = (c >> (plane * 2)) & 1;
                let b1 = (c >> (plane * 2 + 1)) & 1;
                self.ram[off] = (self.ram[off] & mask) | (b0 << bit);
                self.ram[off1] = (self.ram[off1] & mask) | (b1 << bit);
            }
        }
        self.plot_valid = [false; 8];
    }

    fn plot_pixel(&mut self, x: u16, y: u8) {
        let mut c = self.color;
        if (self.cmode & 0x02) != 0 {
            if (((x as u8) ^ y) & 1) != 0 {
                c >>= 4;
            } else {
                c &= 0x0F;
            }
        }
        if (self.cmode & 0x01) == 0 {
            let transparent = match self.scmr & 0x03 {
                0 => (c & 0x03) == 0,
                1 => (c & 0x0F) == 0,
                _ => c == 0,
            };
            if transparent {
                return;
            }
        }
        let x = x & 0xFF;
        let tile_x = x & !7;
        if tile_x != self.plot_x || y != self.plot_y {
            self.flush_plot_cache();
            self.plot_x = tile_x;
            self.plot_y = y;
        }
        let px = (x & 7) as usize;
        self.plot_pix[px] = c;
        self.plot_valid[px] = true;
        if self.plot_valid.iter().all(|&v| v) {
            self.flush_plot_cache();
        }
    }

    fn read_pixel(&mut self, x: u16, y: u8) -> u8 {
        self.flush_plot_cache();
        let x = x & 0xFF;
        let bpp = match self.scmr & 0x03 {
            0 => 2,
            1 => 4,
            _ => 8,
        };
        let base = self.tile_addr((x as usize) >> 3, (y as usize) >> 3, bpp);
        let py = (y as usize) & 7;
        let bit = 7 - ((x as usize) & 7);
        let len = self.ram.len();
        let mut c = 0u8;
        for plane in 0..(bpp / 2) {
            let off = (base + plane * 16 + py * 2) % len;
            let off1 = (off + 1) % len;
            let b0 = (self.ram[off] >> bit) & 1;
            let b1 = (self.ram[off1] >> bit) & 1;
            c |= (b0 << (plane * 2)) | (b1 << (plane * 2 + 1));
        }
        c
    }

    pub fn step_master_cycles(&mut self, master_cycles: u32, rom: &[u8]) {
        if !self.is_running() {
            return;
        }
        self.cycle_accum += master_cycles as i32;
        let div = if (self.clsr & 1) != 0 { 1 } else { 2 };
        while self.cycle_accum >= div && self.is_running() {
            let cyc = self.step_instruction(rom);
            self.cycle_accum -= (cyc as i32) * div;
        }
    }

    fn step_instruction(&mut self, rom: &[u8]) -> u32 {
        let op = self.fetch(rom);
        let a1 = self.alt1();
        let a2 = self.alt2();

        match op {
            // STOP
            0x00 => {
                self.flush_plot_cache();
                self.sfr = (self.sfr & !0x0020) | 0x8000;
                self.pipeline_valid = false;
                self.clear_prefix();
                1
            }
            // NOP
            0x01 => {
                self.clear_prefix();
                1
            }
            // CACHE
            0x02 => {
                let new_cbr = self.read_reg_src(15) & 0xFFF0;
                if self.cbr != new_cbr {
                    self.cbr = new_cbr;
                    self.cache_valid = 0;
                }
                self.clear_prefix();
                1
            }
            // LSR
            0x03 => {
                let v = self.read_reg_src(self.sreg);
                self.set_c((v & 1) != 0);
                let res = self.set_sz(v >> 1);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // ROL
            0x04 => {
                let v = self.read_reg_src(self.sreg);
                let c = if (self.sfr & 0x0004) != 0 { 1 } else { 0 };
                self.set_c((v & 0x8000) != 0);
                let res = self.set_sz((v << 1) | c);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // Branches
            0x05..=0x0F => {
                let off = self.fetch(rom) as i8 as i16;
                let s = (self.sfr & 0x0008) != 0;
                let ov = (self.sfr & 0x0010) != 0;
                let z = (self.sfr & 0x0002) != 0;
                let c = (self.sfr & 0x0004) != 0;
                let take = match op {
                    0x05 => true,          // BRA
                    0x06 => s == ov,       // BGE
                    0x07 => s != ov,       // BLT
                    0x08 => !z,            // BNE
                    0x09 => z,             // BEQ
                    0x0A => !s,            // BPL
                    0x0B => s,             // BMI
                    0x0C => !c,            // BCC
                    0x0D => c,             // BCS
                    0x0E => !ov,           // BVC
                    _ => ov,               // BVS
                };
                if take {
                    self.r[15] = self.r[15].wrapping_sub(1).wrapping_add_signed(off);
                }
                2
            }
            // TO rn
            0x10..=0x1F => {
                let n = (op & 0x0F) as usize;
                if (self.sfr & 0x1000) != 0 {
                    // MOVE (B flag)
                    let v = self.read_reg_src(self.sreg);
                    self.write_reg_dest(n, v, rom);
                    self.sfr &= !0x1000;
                    self.clear_prefix();
                } else {
                    self.dreg = n;
                }
                1
            }
            // WITH rn
            0x20..=0x2F => {
                let n = (op & 0x0F) as usize;
                self.sreg = n;
                self.dreg = n;
                self.sfr = (self.sfr & !0x0300) | 0x1000; // B flag
                1
            }
            // STW (rn) / STB (rn)
            0x30..=0x3B => {
                let addr = self.read_reg_src((op & 0x0F) as usize);
                self.last_ram_addr = addr;
                let v = self.read_reg_src(self.sreg);
                let b = self.rambr;
                self.write_ram_byte(b, addr, v as u8);
                if !a1 {
                    self.write_ram_byte(b, addr ^ 1, (v >> 8) as u8);
                }
                self.clear_prefix();
                2
            }
            // LOOP (pipeline keeps prefetched byte -> 1-byte delay slot)
            0x3C => {
                self.r[12] = self.r[12].wrapping_sub(1);
                let v = self.r[12];
                self.set_sz(v);
                if v != 0 {
                    self.r[15] = self.r[13];
                }
                self.clear_prefix();
                1
            }
            // ALT1 / ALT2 / ALT3
            0x3D => { self.sfr = (self.sfr & !0x0300) | 0x0100; 1 }
            0x3E => { self.sfr = (self.sfr & !0x0300) | 0x0200; 1 }
            0x3F => { self.sfr |= 0x0300; 1 }
            // LDW (rn) / LDB (rn)
            0x40..=0x4B => {
                let addr = self.read_reg_src((op & 0x0F) as usize);
                self.last_ram_addr = addr;
                let lo = self.read_ram_byte(self.rambr, addr) as u16;
                let v = if a1 {
                    lo
                } else {
                    let hi = self.read_ram_byte(self.rambr, addr ^ 1) as u16;
                    (hi << 8) | lo
                };
                let d = self.dreg;
                self.write_reg_dest(d, v, rom);
                self.clear_prefix();
                2
            }
            // PLOT / RPIX
            0x4C => {
                if a1 {
                    let x = self.r[1];
                    let y = self.r[2] as u8;
                    let c = self.read_pixel(x, y) as u16;
                    self.set_sz(c);
                    let d = self.dreg;
                    self.write_reg_dest(d, c, rom);
                } else {
                    let x = self.r[1];
                    let y = self.r[2] as u8;
                    self.plot_pixel(x, y);
                    self.r[1] = x.wrapping_add(1);
                }
                self.clear_prefix();
                1
            }
            // SWAP
            0x4D => {
                let v = self.read_reg_src(self.sreg).rotate_left(8);
                self.set_sz(v);
                let d = self.dreg;
                self.write_reg_dest(d, v, rom);
                self.clear_prefix();
                1
            }
            // COLOR / CMODE
            0x4E => {
                let v = self.read_reg_src(self.sreg) as u8;
                if a1 {
                    self.flush_plot_cache();
                    self.cmode = v;
                } else {
                    let mut c = v;
                    if (self.cmode & 0x04) != 0 {
                        c = (c & 0xF0) | (c >> 4);
                    }
                    if (self.cmode & 0x08) != 0 {
                        c = (self.color & 0xF0) | (c & 0x0F);
                    }
                    self.color = c;
                }
                self.clear_prefix();
                1
            }
            // NOT
            0x4F => {
                let res = self.set_sz(!self.read_reg_src(self.sreg));
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // ADD / ADC
            0x50..=0x5F => {
                let a = self.read_reg_src(self.sreg);
                let b = if a2 { (op & 0x0F) as u16 } else { self.read_reg_src((op & 0x0F) as usize) };
                let c = if a1 && (self.sfr & 0x0004) != 0 { 1u32 } else { 0u32 };
                let sum = (a as u32) + (b as u32) + c;
                let res = sum as u16;
                self.set_c(sum > 0xFFFF);
                self.set_ov((!(a ^ b) & (a ^ res) & 0x8000) != 0);
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // SUB / SBC / CMP
            0x60..=0x6F => {
                let a = self.read_reg_src(self.sreg);
                let b = if a2 && !a1 { (op & 0x0F) as u16 } else { self.read_reg_src((op & 0x0F) as usize) };
                let borrow = if a1 && !a2 && (self.sfr & 0x0004) == 0 { 1i32 } else { 0i32 };
                let diff = (a as i32) - (b as i32) - borrow;
                let res = diff as u16;
                self.set_c(diff >= 0);
                self.set_ov(((a ^ b) & (a ^ res) & 0x8000) != 0);
                self.set_sz(res);
                if !(a1 && a2) {
                    let d = self.dreg;
                    self.write_reg_dest(d, res, rom);
                }
                self.clear_prefix();
                1
            }
            // MERGE
            0x70 => {
                let res = (self.r[7] & 0xFF00) | (self.r[8] >> 8);
                if (res & 0x8080) != 0 { self.sfr |= 0x0008; } else { self.sfr &= !0x0008; }
                self.set_ov((res & 0xC0C0) != 0);
                self.set_c((res & 0xE0E0) != 0);
                if (res & 0xF0F0) != 0 { self.sfr |= 0x0002; } else { self.sfr &= !0x0002; }
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // AND / BIC
            0x71..=0x7F => {
                let a = self.read_reg_src(self.sreg);
                let b = if a2 { (op & 0x0F) as u16 } else { self.read_reg_src((op & 0x0F) as usize) };
                let res = if a1 { a & !b } else { a & b };
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // MULT / UMULT
            0x80..=0x8F => {
                let a = self.read_reg_src(self.sreg);
                let b = if a2 { (op & 0x0F) as u16 } else { self.read_reg_src((op & 0x0F) as usize) };
                let res = if a1 {
                    ((a as u8 as u16) * (b as u8 as u16)) as u16
                } else {
                    ((a as i8 as i16) * (b as i8 as i16)) as u16
                };
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                if (self.cfgr & 0x20) != 0 { 1 } else { 2 }
            }
            // SBK
            0x90 => {
                let v = self.read_reg_src(self.sreg);
                let b = self.rambr;
                let addr = self.last_ram_addr;
                self.write_ram_byte(b, addr, v as u8);
                self.write_ram_byte(b, addr ^ 1, (v >> 8) as u8);
                self.clear_prefix();
                2
            }
            // LINK #n
            0x91..=0x94 => {
                let n = (op & 0x0F) as u16;
                self.r[11] = self.r[15].wrapping_sub(1).wrapping_add(n);
                self.clear_prefix();
                1
            }
            // SEX
            0x95 => {
                let res = (self.read_reg_src(self.sreg) as i8 as i16) as u16;
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // ASR / DIV2
            0x96 => {
                let v = self.read_reg_src(self.sreg) as i16;
                self.set_c((v & 1) != 0);
                let res = if a1 && v == -1 { 0 } else { (v >> 1) as u16 };
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // ROR
            0x97 => {
                let v = self.read_reg_src(self.sreg);
                let c = if (self.sfr & 0x0004) != 0 { 0x8000 } else { 0 };
                self.set_c((v & 1) != 0);
                let res = self.set_sz((v >> 1) | c);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // JMP rn / LJMP rn
            0x98..=0x9D => {
                let n = (op & 0x0F) as usize;
                if a1 {
                    self.pbr = (self.r[n] & 0x7F) as u8;
                    self.r[15] = self.read_reg_src(self.sreg);
                    self.cbr = self.r[15] & 0xFFF0;
                    self.cache_valid = 0;
                } else {
                    self.r[15] = self.r[n];
                }
                self.clear_prefix();
                1
            }
            // LOB
            0x9E => {
                let res = self.read_reg_src(self.sreg) & 0x00FF;
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // FMULT / LMULT
            0x9F => {
                let a = self.read_reg_src(self.sreg) as i16 as i32;
                let b = self.r[6] as i16 as i32;
                let prod = (a * b) as u32;
                if a1 {
                    self.r[4] = prod as u16;
                }
                let hi = (prod >> 16) as u16;
                self.set_c((prod & 0x8000) != 0);
                self.set_sz(hi);
                let d = self.dreg;
                self.write_reg_dest(d, hi, rom);
                self.clear_prefix();
                if (self.cfgr & 0x20) != 0 { 4 } else { 8 }
            }
            // IBT / LMS / SMS
            0xA0..=0xAF => {
                let n = (op & 0x0F) as usize;
                let imm = self.fetch(rom);
                if a1 {
                    let addr = (imm as u16) << 1;
                    self.last_ram_addr = addr;
                    let lo = self.read_ram_byte(self.rambr, addr) as u16;
                    let hi = self.read_ram_byte(self.rambr, addr.wrapping_add(1)) as u16;
                    self.write_reg_dest(n, (hi << 8) | lo, rom);
                } else if a2 {
                    let addr = (imm as u16) << 1;
                    self.last_ram_addr = addr;
                    let v = self.read_reg_src(n);
                    let b = self.rambr;
                    self.write_ram_byte(b, addr, v as u8);
                    self.write_ram_byte(b, addr.wrapping_add(1), (v >> 8) as u8);
                } else {
                    self.write_reg_dest(n, (imm as i8 as i16) as u16, rom);
                }
                self.clear_prefix();
                2
            }
            // FROM rn
            0xB0..=0xBF => {
                let n = (op & 0x0F) as usize;
                if (self.sfr & 0x1000) != 0 {
                    let v = self.read_reg_src(n);
                    self.set_sz(v);
                    self.set_ov((v & 0x0080) != 0);
                    let d = self.dreg;
                    self.write_reg_dest(d, v, rom);
                    self.clear_prefix();
                } else {
                    self.sreg = n;
                }
                1
            }
            // HIB
            0xC0 => {
                let res = self.read_reg_src(self.sreg) >> 8;
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // OR / XOR
            0xC1..=0xCF => {
                let a = self.read_reg_src(self.sreg);
                let b = if a2 { (op & 0x0F) as u16 } else { self.read_reg_src((op & 0x0F) as usize) };
                let res = if a1 { a ^ b } else { a | b };
                self.set_sz(res);
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // INC rn
            0xD0..=0xDE => {
                let n = (op & 0x0F) as usize;
                let res = self.set_sz(self.r[n].wrapping_add(1));
                self.write_reg_dest(n, res, rom);
                self.clear_prefix();
                1
            }
            // GETC / RAMB / ROMB
            0xDF => {
                if a1 && a2 {
                    self.rombr = (self.read_reg_src(self.sreg) & 0x7F) as u8;
                } else if a2 {
                    self.rambr = (self.read_reg_src(self.sreg) & 1) as u8;
                } else {
                    if self.r14_dirty {
                        self.rom_buf = Self::read_rom_byte(rom, self.rombr, self.r[14]);
                        self.r14_dirty = false;
                    }
                    let mut c = self.rom_buf;
                    if (self.cmode & 0x04) != 0 {
                        c = (c & 0xF0) | (c >> 4);
                    }
                    if (self.cmode & 0x08) != 0 {
                        c = (self.color & 0xF0) | (c & 0x0F);
                    }
                    self.color = c;
                }
                self.clear_prefix();
                1
            }
            // DEC rn
            0xE0..=0xEE => {
                let n = (op & 0x0F) as usize;
                let res = self.set_sz(self.r[n].wrapping_sub(1));
                self.write_reg_dest(n, res, rom);
                self.clear_prefix();
                1
            }
            // GETB / GETBH / GETBL / GETBS
            0xEF => {
                if self.r14_dirty {
                    self.rom_buf = Self::read_rom_byte(rom, self.rombr, self.r[14]);
                    self.r14_dirty = false;
                }
                let b = self.rom_buf;
                let res = match (a1, a2) {
                    (false, false) => b as u16,
                    (true, false) => (self.read_reg_src(self.sreg) & 0x00FF) | ((b as u16) << 8),
                    (false, true) => (self.read_reg_src(self.sreg) & 0xFF00) | (b as u16),
                    (true, true) => (b as i8 as i16) as u16,
                };
                let d = self.dreg;
                self.write_reg_dest(d, res, rom);
                self.clear_prefix();
                1
            }
            // IWT / LM / SM
            0xF0..=0xFF => {
                let n = (op & 0x0F) as usize;
                let lo = self.fetch(rom) as u16;
                let hi = self.fetch(rom) as u16;
                let imm = (hi << 8) | lo;
                if a1 {
                    self.last_ram_addr = imm;
                    let lo = self.read_ram_byte(self.rambr, imm) as u16;
                    let hi = self.read_ram_byte(self.rambr, imm ^ 1) as u16;
                    self.write_reg_dest(n, (hi << 8) | lo, rom);
                } else if a2 {
                    self.last_ram_addr = imm;
                    let v = self.read_reg_src(n);
                    let b = self.rambr;
                    self.write_ram_byte(b, imm, v as u8);
                    self.write_ram_byte(b, imm ^ 1, (v >> 8) as u8);
                } else {
                    self.write_reg_dest(n, imm, rom);
                }
                self.clear_prefix();
                3
            }
        }
    }
}
