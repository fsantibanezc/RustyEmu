use emu_common::{Console, EmuError, JoypadState};
use serde::{Deserialize, Serialize};

use crate::cartridge::Cartridge;
use crate::cpu::{Cpu65816, SnesBus};
use crate::ppu::{Ppu, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::spc::Spc700;
use crate::superfx::SuperFx;

#[derive(Clone, Default, Serialize, Deserialize)]
struct DmaChannel {
    dmap: u8,
    bbad: u8,
    a1t: u16,
    a1b: u8,
    das: u16,
    dasb: u8,
    a2a: u16,
    nltr: u8,
    hdma_do_transfer: bool,
    hdma_terminated: bool,
}

#[derive(Serialize, Deserialize)]
struct SnesSnapshot {
    cpu: Cpu65816,
    ppu: Ppu,
    spc: Spc700,
    superfx: Option<SuperFx>,
    wram: Vec<u8>,
    sram: Vec<u8>,
    dma: [DmaChannel; 8],
    wmadd: u32,
    pub nmitimen: u8,
    wrio: u8,
    wrmpya: u8,
    wrmpyb: u8,
    wrdiv: u16,
    wrdivb: u8,
    htime: u16,
    vtime: u16,
    hdmaen: u8,
    memsel: u8,
    rdnmi: u8,
    timeup: u8,
    hvbjoy: u8,
    rddiv: u16,
    rdmpy: u16,
    pub joy_auto: [u16; 4],
    scanline: u16,
    scanline_cycles: u32,
    open_bus: u8,
    nmi_pending: bool,
    irq_pending: bool,
    ctrl_strobe: bool,
    ctrl_shift: [u16; 2],
}

pub struct Snes {
    pub cpu: Cpu65816,
    pub ppu: Ppu,
    pub spc: Spc700,
    pub superfx: Option<SuperFx>,
    pub cart: Cartridge,
    pub wram: Vec<u8>,
    dma: [DmaChannel; 8],

    wmadd: u32,
    pub nmitimen: u8,
    wrio: u8,
    wrmpya: u8,
    wrmpyb: u8,
    wrdiv: u16,
    wrdivb: u8,
    htime: u16,
    vtime: u16,
    hdmaen: u8,
    memsel: u8,

    rdnmi: u8,
    timeup: u8,
    hvbjoy: u8,
    rddiv: u16,
    rdmpy: u16,

    ctrl_state: [JoypadState; 2],
    ctrl_strobe: bool,
    ctrl_shift: [u16; 2],
    pub joy_auto: [u16; 4],

    scanline: u16,
    scanline_cycles: u32,
    frame_done: bool,
    open_bus: u8,
    nmi_pending: bool,
    irq_pending: bool,
}

impl Snes {
    pub fn from_bytes(data: &[u8]) -> Result<Self, EmuError> {
        let cart = Cartridge::from_bytes(data)?;
        let superfx = if cart.has_superfx {
            Some(SuperFx::new(cart.expansion_ram_size))
        } else {
            None
        };
        let mut snes = Self {
            cpu: Cpu65816::new(),
            ppu: Ppu::new(),
            spc: Spc700::new(),
            superfx,
            cart,
            wram: vec![0; 128 * 1024],
            dma: Default::default(),
            wmadd: 0,
            nmitimen: 0,
            wrio: 0xFF,
            wrmpya: 0xFF,
            wrmpyb: 0,
            wrdiv: 0xFFFF,
            wrdivb: 0,
            htime: 0x1FF,
            vtime: 0x1FF,
            hdmaen: 0,
            memsel: 0,
            rdnmi: 0x02,
            timeup: 0,
            hvbjoy: 0,
            rddiv: 0,
            rdmpy: 0,
            ctrl_state: [JoypadState::default(); 2],
            ctrl_strobe: false,
            ctrl_shift: [0xFFFF; 2],
            joy_auto: [0; 4],
            scanline: 0,
            scanline_cycles: 0,
            frame_done: false,
            open_bus: 0,
            nmi_pending: false,
            irq_pending: false,
        };
        snes.reset();
        Ok(snes)
    }

    fn access_speed(&self, bank: u8, addr: u16) -> u32 {
        let fast = (self.memsel & 1) != 0 && bank >= 0x80;
        if (bank & 0x7F) < 0x40 {
            match addr {
                0x0000..=0x1FFF => 8,
                0x2000..=0x3FFF => 6,
                0x4000..=0x41FF => 12,
                0x4200..=0x5FFF => 6,
                0x6000..=0x7FFF => 8,
                0x8000..=0xFFFF => if fast { 6 } else { 8 },
            }
        } else if (0x7E..=0x7F).contains(&bank) {
            8
        } else if fast {
            6
        } else {
            8
        }
    }

    fn check_hv_irq_range(&mut self, prev_cyc: u32, end_cyc: u32, start_of_line: bool) {
        let prev_dot = (prev_cyc / 4) as u16;
        let h_dot = (end_cyc / 4) as u16;
        let h_crossed = if start_of_line {
            self.htime <= h_dot
        } else {
            (self.htime == 0 && prev_cyc == 0 && end_cyc > 0)
                || (prev_dot < self.htime && h_dot >= self.htime)
        };
        let v_crossed = start_of_line && self.scanline == self.vtime;
        match (self.nmitimen >> 4) & 0x03 {
            1 if h_crossed => {
                self.timeup = 0x80;
                self.irq_pending = true;
            }
            2 if v_crossed => {
                self.timeup = 0x80;
                self.irq_pending = true;
            }
            3 if self.scanline == self.vtime && h_crossed => {
                self.timeup = 0x80;
                self.irq_pending = true;
            }
            _ => {}
        }
    }

    fn advance_master(&mut self, cycles: u32) {
        self.spc.step_master_cycles(cycles);
        if let Some(sfx) = &mut self.superfx {
            sfx.step_master_cycles(cycles, &self.cart.rom);
        }
        let prev_cyc = self.scanline_cycles;
        self.scanline_cycles += cycles;

        // Check H/V IRQ on current scanline up to 1364
        self.check_hv_irq_range(prev_cyc, self.scanline_cycles.min(1363), prev_cyc == 0 && self.scanline == 0);

        if self.scanline_cycles >= 1364 {
            self.scanline_cycles -= 1364;
            if self.scanline > 0 && self.scanline < 225 {
                if self.hdmaen != 0 {
                    self.run_hdma_scanline();
                }
                self.ppu.render_scanline(self.scanline);
            }

            self.scanline += 1;
            if self.scanline == 225 {
                self.hvbjoy |= 0x80;
                self.rdnmi |= 0x80;
                if (self.nmitimen & 0x80) != 0 {
                    self.nmi_pending = true;
                }
                if (self.nmitimen & 0x01) != 0 {
                    self.joy_auto[0] = self.ctrl_state[0].to_snes_bits();
                    self.joy_auto[1] = self.ctrl_state[1].to_snes_bits();
                    self.ctrl_shift[0] = 0xFFFF;
                    self.ctrl_shift[1] = 0xFFFF;
                }
            } else if self.scanline >= 262 {
                self.scanline = 0;
                self.hvbjoy &= !0x80;
                self.rdnmi &= !0x80;
                self.init_hdma();
                self.frame_done = true;
            }
            self.check_hv_irq_range(0, self.scanline_cycles, true);
        }
    }

    fn run_dma(&mut self, mask: u8) {
        for ch in 0..8 {
            if (mask & (1 << ch)) == 0 {
                continue;
            }
            let dmap = self.dma[ch].dmap;
            let bbad = 0x2100 | (self.dma[ch].bbad as u16);
            let dir_b_to_a = (dmap & 0x80) != 0;
            let fixed = (dmap & 0x08) != 0;
            let dec = (dmap & 0x10) != 0;
            let mode = dmap & 0x07;
            let mut count = self.dma[ch].das as u32;
            if count == 0 {
                count = 0x10000;
            }

            let offsets: &[u16] = match mode {
                0 => &[0],
                1 => &[0, 1],
                2 | 6 => &[0, 0],
                3 | 7 => &[0, 0, 1, 1],
                4 => &[0, 1, 2, 3],
                _ => &[0, 1, 0, 1],
            };

            let mut step = 0usize;
            while count > 0 {
                let b_addr = 0x2100 | ((bbad.wrapping_add(offsets[step % offsets.len()])) & 0x00FF);
                let a_bank = self.dma[ch].a1b;
                let a_addr = self.dma[ch].a1t;
                if dir_b_to_a {
                    let v = self.bus_read_raw(0, b_addr);
                    self.bus_write_raw(a_bank, a_addr, v);
                } else {
                    let v = self.bus_read_raw(a_bank, a_addr);
                    self.bus_write_raw(0, b_addr, v);
                }
                if !fixed {
                    self.dma[ch].a1t = if dec {
                        a_addr.wrapping_sub(1)
                    } else {
                        a_addr.wrapping_add(1)
                    };
                }
                self.advance_master(8);
                count -= 1;
                step += 1;
            }
            self.dma[ch].das = 0;
        }
    }

    fn init_hdma(&mut self) {
        for ch in 0..8 {
            self.dma[ch].hdma_terminated = false;
            self.dma[ch].hdma_do_transfer = false;
            if (self.hdmaen & (1 << ch)) == 0 {
                continue;
            }
            self.dma[ch].a2a = self.dma[ch].a1t;
            let nltr = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a);
            self.dma[ch].a2a = self.dma[ch].a2a.wrapping_add(1);
            self.dma[ch].nltr = nltr;
            if nltr == 0 {
                self.dma[ch].hdma_terminated = true;
            } else {
                if (self.dma[ch].dmap & 0x40) != 0 {
                    let lo = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a) as u16;
                    let hi = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a.wrapping_add(1)) as u16;
                    self.dma[ch].a2a = self.dma[ch].a2a.wrapping_add(2);
                    self.dma[ch].das = (hi << 8) | lo;
                }
                self.dma[ch].hdma_do_transfer = true;
            }
        }
    }

    fn run_hdma_scanline(&mut self) {
        for ch in 0..8 {
            if (self.hdmaen & (1 << ch)) == 0 || self.dma[ch].hdma_terminated {
                continue;
            }
            if self.dma[ch].hdma_do_transfer {
                let dmap = self.dma[ch].dmap;
                let bbad = 0x2100 | (self.dma[ch].bbad as u16);
                let indirect = (dmap & 0x40) != 0;
                let offsets: &[u16] = match dmap & 0x07 {
                    0 => &[0],
                    1 => &[0, 1],
                    2 | 6 => &[0, 0],
                    3 | 7 => &[0, 0, 1, 1],
                    4 => &[0, 1, 2, 3],
                    _ => &[0, 1, 0, 1],
                };
                for &off in offsets {
                    let (src_bank, src_addr) = if indirect {
                        let a = self.dma[ch].das;
                        self.dma[ch].das = a.wrapping_add(1);
                        (self.dma[ch].dasb, a)
                    } else {
                        let a = self.dma[ch].a2a;
                        self.dma[ch].a2a = a.wrapping_add(1);
                        (self.dma[ch].a1b, a)
                    };
                    let v = self.bus_read_raw(src_bank, src_addr);
                    let b_addr = 0x2100 | ((bbad.wrapping_add(off)) & 0x00FF);
                    self.bus_write_raw(0, b_addr, v);
                }
            }

            let count = (self.dma[ch].nltr & 0x7F).wrapping_sub(1) & 0x7F;
            let repeat = (self.dma[ch].nltr & 0x80) != 0;
            self.dma[ch].nltr = (self.dma[ch].nltr & 0x80) | count;
            self.dma[ch].hdma_do_transfer = repeat;

            if count == 0 {
                let next = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a);
                self.dma[ch].a2a = self.dma[ch].a2a.wrapping_add(1);
                self.dma[ch].nltr = next;
                if next == 0 {
                    self.dma[ch].hdma_terminated = true;
                } else {
                    if (self.dma[ch].dmap & 0x40) != 0 {
                        let lo = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a) as u16;
                        let hi = self.bus_read_raw(self.dma[ch].a1b, self.dma[ch].a2a.wrapping_add(1)) as u16;
                        self.dma[ch].a2a = self.dma[ch].a2a.wrapping_add(2);
                        self.dma[ch].das = (hi << 8) | lo;
                    }
                    self.dma[ch].hdma_do_transfer = true;
                }
            }
        }
    }

    fn bus_read_raw(&mut self, bank: u8, addr: u16) -> u8 {
        let val = match bank {
            0x7E..=0x7F => {
                let idx = (((bank - 0x7E) as usize) << 16) | (addr as usize);
                self.wram[idx]
            }
            _ if (bank & 0x7F) < 0x40 => match addr {
                0x0000..=0x1FFF => self.wram[addr as usize],
                0x2100..=0x213F => {
                    let h = (self.scanline_cycles / 4) as u16;
                    self.ppu.read_reg(addr, h, self.scanline, self.open_bus)
                }
                0x2140..=0x217F => self.spc.cpu_read_port((addr & 3) as usize),
                0x2180 => {
                    let v = self.wram[(self.wmadd as usize) & 0x1FFFF];
                    self.wmadd = (self.wmadd + 1) & 0x1FFFF;
                    v
                }
                0x3000..=0x32FF => {
                    if let Some(sfx) = &mut self.superfx {
                        sfx.read_reg(addr)
                    } else {
                        self.open_bus
                    }
                }
                0x4016 => {
                    let b = if self.ctrl_strobe {
                        ((self.ctrl_state[0].to_snes_bits() >> 15) as u8) & 1
                    } else {
                        let b = ((self.ctrl_shift[0] >> 15) as u8) & 1;
                        self.ctrl_shift[0] = (self.ctrl_shift[0] << 1) | 1;
                        b
                    };
                    (self.open_bus & 0xFC) | b
                }
                0x4017 => {
                    let b = if self.ctrl_strobe {
                        ((self.ctrl_state[1].to_snes_bits() >> 15) as u8) & 1
                    } else {
                        let b = ((self.ctrl_shift[1] >> 15) as u8) & 1;
                        self.ctrl_shift[1] = (self.ctrl_shift[1] << 1) | 1;
                        b
                    };
                    (self.open_bus & 0xFC) | b
                }
                0x4210 => {
                    let v = (self.open_bus & 0x70) | (self.rdnmi & 0x8F);
                    self.rdnmi &= !0x80;
                    v
                }
                0x4211 => {
                    let v = (self.open_bus & 0x7F) | (self.timeup & 0x80);
                    self.timeup = 0;
                    self.irq_pending = false;
                    v
                }
                0x4212 => {
                    let h_dot = self.scanline_cycles / 4;
                    let hblank = if !(22..274).contains(&h_dot) { 0x40 } else { 0 };
                    (self.open_bus & 0x3E) | (self.hvbjoy & 0x81) | hblank
                }
                0x4214 => self.rddiv as u8,
                0x4215 => (self.rddiv >> 8) as u8,
                0x4216 => self.rdmpy as u8,
                0x4217 => (self.rdmpy >> 8) as u8,
                0x4218..=0x421F => {
                    let idx = ((addr - 0x4218) >> 1) as usize;
                    if (addr & 1) == 0 {
                        self.joy_auto[idx] as u8
                    } else {
                        (self.joy_auto[idx] >> 8) as u8
                    }
                }
                0x4300..=0x437F => {
                    let ch = ((addr >> 4) & 7) as usize;
                    match addr & 0x0F {
                        0x0 => self.dma[ch].dmap,
                        0x1 => self.dma[ch].bbad,
                        0x2 => self.dma[ch].a1t as u8,
                        0x3 => (self.dma[ch].a1t >> 8) as u8,
                        0x4 => self.dma[ch].a1b,
                        0x5 => self.dma[ch].das as u8,
                        0x6 => (self.dma[ch].das >> 8) as u8,
                        0x7 => self.dma[ch].dasb,
                        0x8 => self.dma[ch].a2a as u8,
                        0x9 => (self.dma[ch].a2a >> 8) as u8,
                        0xA => self.dma[ch].nltr,
                        _ => self.open_bus,
                    }
                }
                0x6000..=0x7FFF => {
                    if let Some(sfx) = &self.superfx {
                        if sfx.is_running() && (sfx.scmr & 0x08) != 0 {
                            self.open_bus
                        } else {
                            sfx.ram[(addr as usize) & 0x1FFF]
                        }
                    } else {
                        self.cart.read_sram(bank, addr).unwrap_or(self.open_bus)
                    }
                }
                0x8000..=0xFFFF => {
                    if let Some(sfx) = &self.superfx {
                        if sfx.is_running() && (sfx.scmr & 0x10) != 0 && addr < 0xFFE0 {
                            self.open_bus
                        } else {
                            self.cart.read_rom(bank, addr)
                        }
                    } else {
                        self.cart.read_rom(bank, addr)
                    }
                }
                _ => self.open_bus,
            },
            0x70..=0x73 | 0xF0..=0xF3 if self.superfx.is_some() => {
                let sfx = self.superfx.as_ref().unwrap();
                if sfx.is_running() && (sfx.scmr & 0x08) != 0 {
                    self.open_bus
                } else {
                    let idx = (((bank & 1) as usize) << 16) | (addr as usize);
                    sfx.ram[idx % sfx.ram.len()]
                }
            }
            _ => {
                if let Some(sfx) = &self.superfx {
                    if sfx.is_running() && (sfx.scmr & 0x10) != 0 {
                        self.open_bus
                    } else {
                        self.cart
                            .read_sram(bank, addr)
                            .unwrap_or_else(|| self.cart.read_rom(bank, addr))
                    }
                } else {
                    self.cart
                        .read_sram(bank, addr)
                        .unwrap_or_else(|| self.cart.read_rom(bank, addr))
                }
            }
        };
        self.open_bus = val;
        val
    }

    fn bus_write_raw(&mut self, bank: u8, addr: u16, val: u8) {
        self.open_bus = val;
        match bank {
            0x7E..=0x7F => {
                let idx = (((bank - 0x7E) as usize) << 16) | (addr as usize);
                self.wram[idx] = val;
            }
            _ if (bank & 0x7F) < 0x40 => match addr {
                0x0000..=0x1FFF => self.wram[addr as usize] = val,
                0x2100..=0x213F => self.ppu.write_reg(addr, val),
                0x2140..=0x217F => self.spc.cpu_write_port((addr & 3) as usize, val),
                0x2180 => {
                    self.wram[(self.wmadd as usize) & 0x1FFFF] = val;
                    self.wmadd = (self.wmadd + 1) & 0x1FFFF;
                }
                0x2181 => self.wmadd = (self.wmadd & 0x1FF00) | (val as u32),
                0x2182 => self.wmadd = (self.wmadd & 0x100FF) | ((val as u32) << 8),
                0x2183 => self.wmadd = (self.wmadd & 0x0FFFF) | (((val as u32) & 1) << 16),
                0x3000..=0x32FF => {
                    if let Some(sfx) = &mut self.superfx {
                        sfx.write_reg(addr, val);
                    }
                }
                0x4016 => {
                    let s = (val & 1) != 0;
                    if self.ctrl_strobe && !s {
                        self.ctrl_shift[0] = self.ctrl_state[0].to_snes_bits();
                        self.ctrl_shift[1] = self.ctrl_state[1].to_snes_bits();
                    }
                    self.ctrl_strobe = s;
                }
                0x4200 => {
                    let old = self.nmitimen;
                    self.nmitimen = val;
                    if (val & 0x30) == 0 {
                        self.timeup = 0;
                        self.irq_pending = false;
                    }
                    if (old & 0x80) == 0 && (val & 0x80) != 0 && (self.rdnmi & 0x80) != 0 {
                        self.nmi_pending = true;
                    }
                }
                0x4201 => self.wrio = val,
                0x4202 => self.wrmpya = val,
                0x4203 => {
                    self.wrmpyb = val;
                    self.rdmpy = (self.wrmpya as u16) * (val as u16);
                }
                0x4204 => self.wrdiv = (self.wrdiv & 0xFF00) | (val as u16),
                0x4205 => self.wrdiv = (self.wrdiv & 0x00FF) | ((val as u16) << 8),
                0x4206 => {
                    self.wrdivb = val;
                    if val == 0 {
                        self.rddiv = 0xFFFF;
                        self.rdmpy = self.wrdiv;
                    } else {
                        self.rddiv = self.wrdiv / (val as u16);
                        self.rdmpy = self.wrdiv % (val as u16);
                    }
                }
                0x4207 => self.htime = (self.htime & 0x0100) | (val as u16),
                0x4208 => self.htime = (self.htime & 0x00FF) | (((val & 1) as u16) << 8),
                0x4209 => self.vtime = (self.vtime & 0x0100) | (val as u16),
                0x420A => self.vtime = (self.vtime & 0x00FF) | (((val & 1) as u16) << 8),
                0x420B => self.run_dma(val),
                0x420C => self.hdmaen = val,
                0x420D => self.memsel = val,
                0x4300..=0x437F => {
                    let ch = ((addr >> 4) & 7) as usize;
                    match addr & 0x0F {
                        0x0 => self.dma[ch].dmap = val,
                        0x1 => self.dma[ch].bbad = val,
                        0x2 => self.dma[ch].a1t = (self.dma[ch].a1t & 0xFF00) | (val as u16),
                        0x3 => self.dma[ch].a1t = (self.dma[ch].a1t & 0x00FF) | ((val as u16) << 8),
                        0x4 => self.dma[ch].a1b = val,
                        0x5 => self.dma[ch].das = (self.dma[ch].das & 0xFF00) | (val as u16),
                        0x6 => self.dma[ch].das = (self.dma[ch].das & 0x00FF) | ((val as u16) << 8),
                        0x7 => self.dma[ch].dasb = val,
                        0x8 => self.dma[ch].a2a = (self.dma[ch].a2a & 0xFF00) | (val as u16),
                        0x9 => self.dma[ch].a2a = (self.dma[ch].a2a & 0x00FF) | ((val as u16) << 8),
                        0xA => self.dma[ch].nltr = val,
                        _ => {}
                    }
                }
                0x6000..=0x7FFF => {
                    if let Some(sfx) = &mut self.superfx {
                        if !(sfx.is_running() && (sfx.scmr & 0x08) != 0) {
                            let len = sfx.ram.len();
                            sfx.ram[((addr as usize) & 0x1FFF) % len] = val;
                        }
                    } else {
                        let _ = self.cart.write_sram(bank, addr, val);
                    }
                }
                _ => {}
            },
            0x70..=0x73 | 0xF0..=0xF3 if self.superfx.is_some() => {
                let sfx = self.superfx.as_mut().unwrap();
                if !(sfx.is_running() && (sfx.scmr & 0x08) != 0) {
                    let len = sfx.ram.len();
                    let idx = (((bank & 1) as usize) << 16) | (addr as usize);
                    sfx.ram[idx % len] = val;
                }
            }
            _ => {
                let _ = self.cart.write_sram(bank, addr, val);
            }
        }
    }
}

impl SnesBus for Snes {
    fn read(&mut self, bank: u8, addr: u16) -> u8 {
        let cyc = self.access_speed(bank, addr);
        self.advance_master(cyc);
        self.bus_read_raw(bank, addr)
    }

    fn write(&mut self, bank: u8, addr: u16, val: u8) {
        let cyc = self.access_speed(bank, addr);
        self.advance_master(cyc);
        self.bus_write_raw(bank, addr, val);
    }

    fn idle(&mut self, master_cycles: u32) {
        self.advance_master(master_cycles);
    }

    fn poll_nmi(&mut self) -> bool {
        if self.nmi_pending {
            self.nmi_pending = false;
            true
        } else {
            false
        }
    }

    fn poll_irq(&self) -> bool {
        self.irq_pending || self.superfx.as_ref().is_some_and(|s| s.irq_active())
    }
}

impl Snes {
    pub fn step_instruction(&mut self) {
        let mut cpu = std::mem::take(&mut self.cpu);
        cpu.step(self);
        self.cpu = cpu;
    }
}

impl Console for Snes {
    fn screen_width(&self) -> usize {
        SCREEN_WIDTH
    }

    fn screen_height(&self) -> usize {
        SCREEN_HEIGHT
    }

    fn target_fps(&self) -> f64 {
        60.0985
    }

    fn console_name(&self) -> &'static str {
        "SNES"
    }

    fn step_frame(&mut self) {
        self.frame_done = false;
        while !self.frame_done {
            self.step_instruction();
        }
    }

    fn reset(&mut self) {
        self.ppu.reset();
        self.spc.reset();
        if let Some(sfx) = &mut self.superfx {
            sfx.reset();
        }
        self.scanline = 0;
        self.scanline_cycles = 0;
        self.nmi_pending = false;
        self.irq_pending = false;
        self.nmitimen = 0;
        self.wrio = 0xFF;
        self.hdmaen = 0;
        self.memsel = 0;
        self.rdnmi = 0x02;
        self.timeup = 0;
        self.hvbjoy = 0;
        self.open_bus = 0;
        let mut cpu = std::mem::take(&mut self.cpu);
        cpu.reset(self);
        self.cpu = cpu;
    }

    fn frame_buffer(&self) -> &[u32] {
        &self.ppu.framebuffer
    }

    fn drain_audio_samples(&mut self, out: &mut Vec<i16>) {
        self.spc.drain_samples(out);
    }

    fn set_controller(&mut self, port: usize, state: JoypadState) {
        if port < 2 {
            self.ctrl_state[port] = state;
        }
    }

    fn sram(&self) -> Option<&[u8]> {
        if !self.cart.has_battery {
            return None;
        }
        if let Some(sfx) = &self.superfx {
            if !sfx.ram.is_empty() {
                return Some(&sfx.ram);
            }
        }
        if !self.cart.sram.is_empty() {
            Some(&self.cart.sram)
        } else {
            None
        }
    }

    fn load_sram(&mut self, data: &[u8]) -> Result<(), EmuError> {
        if let Some(sfx) = &mut self.superfx {
            let len = data.len().min(sfx.ram.len());
            sfx.ram[..len].copy_from_slice(&data[..len]);
            return Ok(());
        }
        let len = data.len().min(self.cart.sram.len());
        self.cart.sram[..len].copy_from_slice(&data[..len]);
        Ok(())
    }

    fn save_state(&self) -> Result<Vec<u8>, EmuError> {
        let snap = SnesSnapshot {
            cpu: self.cpu.clone(),
            ppu: self.ppu.clone(),
            spc: self.spc.clone(),
            superfx: self.superfx.clone(),
            wram: self.wram.clone(),
            sram: self.cart.sram.clone(),
            dma: self.dma.clone(),
            wmadd: self.wmadd,
            nmitimen: self.nmitimen,
            wrio: self.wrio,
            wrmpya: self.wrmpya,
            wrmpyb: self.wrmpyb,
            wrdiv: self.wrdiv,
            wrdivb: self.wrdivb,
            htime: self.htime,
            vtime: self.vtime,
            hdmaen: self.hdmaen,
            memsel: self.memsel,
            rdnmi: self.rdnmi,
            timeup: self.timeup,
            hvbjoy: self.hvbjoy,
            rddiv: self.rddiv,
            rdmpy: self.rdmpy,
            joy_auto: self.joy_auto,
            scanline: self.scanline,
            scanline_cycles: self.scanline_cycles,
            open_bus: self.open_bus,
            nmi_pending: self.nmi_pending,
            irq_pending: self.irq_pending,
            ctrl_strobe: self.ctrl_strobe,
            ctrl_shift: self.ctrl_shift,
        };
        bincode::serialize(&snap).map_err(|e| EmuError::SaveState(e.to_string()))
    }

    fn load_state(&mut self, data: &[u8]) -> Result<(), EmuError> {
        let snap: SnesSnapshot =
            bincode::deserialize(data).map_err(|e| EmuError::SaveState(e.to_string()))?;
        let fb = std::mem::take(&mut self.ppu.framebuffer);
        self.cpu = snap.cpu;
        self.ppu = snap.ppu;
        self.ppu.framebuffer = fb;
        self.spc = snap.spc;
        self.superfx = snap.superfx;
        if self.wram.len() == snap.wram.len() {
            self.wram.copy_from_slice(&snap.wram);
        }
        if self.cart.sram.len() == snap.sram.len() {
            self.cart.sram.copy_from_slice(&snap.sram);
        }
        self.dma = snap.dma;
        self.wmadd = snap.wmadd;
        self.nmitimen = snap.nmitimen;
        self.wrio = snap.wrio;
        self.wrmpya = snap.wrmpya;
        self.wrmpyb = snap.wrmpyb;
        self.wrdiv = snap.wrdiv;
        self.wrdivb = snap.wrdivb;
        self.htime = snap.htime;
        self.vtime = snap.vtime;
        self.hdmaen = snap.hdmaen;
        self.memsel = snap.memsel;
        self.rdnmi = snap.rdnmi;
        self.timeup = snap.timeup;
        self.hvbjoy = snap.hvbjoy;
        self.rddiv = snap.rddiv;
        self.rdmpy = snap.rdmpy;
        self.joy_auto = snap.joy_auto;
        self.scanline = snap.scanline;
        self.scanline_cycles = snap.scanline_cycles;
        self.open_bus = snap.open_bus;
        self.nmi_pending = snap.nmi_pending;
        self.irq_pending = snap.irq_pending;
        self.ctrl_strobe = snap.ctrl_strobe;
        self.ctrl_shift = snap.ctrl_shift;
        Ok(())
    }
}
