use serde::{Deserialize, Serialize};

pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_HEIGHT: usize = 224;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct BgLayer {
    pub tilemap_addr: u16,
    pub tilemap_size: u8, // 0=32x32, 1=64x32, 2=32x64, 3=64x64
    pub chr_addr: u16,
    pub hofs: u16,
    pub vofs: u16,
    pub tile_16x16: bool,
    pub mosaic: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Ppu {
    pub vram: Vec<u16>,
    pub cgram: Vec<u16>,
    pub oam: Vec<u8>,

    // Registers
    pub inidisp: u8,   // $2100
    pub obsel: u8,     // $2101
    pub oamaddl: u8,   // $2102
    pub oamaddh: u8,   // $2103
    oam_addr: u16,
    oam_latch: u8,
    pub bgmode: u8,    // $2105
    pub mosaic: u8,    // $2106
    pub bgs: [BgLayer; 4],
    bg_ofs_latch: u8,
    m7_latch: u8,

    // VRAM access
    pub vmain: u8,     // $2115
    pub vmadd: u16,    // $2116-$2117
    vram_prefetch: u16,

    // Mode 7 & Multiplier
    pub m7sel: u8,
    pub m7a: i16,
    pub m7b: i16,
    pub m7c: i16,
    pub m7d: i16,
    pub m7x: i16,
    pub m7y: i16,
    pub m7hofs: i16,
    pub m7vofs: i16,
    pub mul_result: i32,

    // CGRAM access
    cgadd: u8,
    cg_second: bool,
    cg_latch: u8,

    // Windows & Color Math
    pub w12sel: u8,
    pub w34sel: u8,
    pub wobjsel: u8,
    pub wh0: u8,
    pub wh1: u8,
    pub wh2: u8,
    pub wh3: u8,
    pub wbglog: u8,
    pub wobjlog: u8,
    pub tm: u8,        // $212C Main screen
    pub ts: u8,        // $212D Sub screen
    pub tmw: u8,
    pub tsw: u8,
    pub cgwsel: u8,    // $2130
    pub cgadsub: u8,   // $2131
    pub fixed_r: u8,
    pub fixed_g: u8,
    pub fixed_b: u8,
    pub setini: u8,    // $2133

    // Counters & Status
    pub h_latch: u16,
    pub v_latch: u16,
    ophct_flip: bool,
    opvct_flip: bool,
    pub stat77: u8,
    pub stat78: u8,

    #[serde(skip, default = "default_fb")]
    pub framebuffer: Vec<u32>,
}

fn default_fb() -> Vec<u32> {
    vec![0; SCREEN_WIDTH * SCREEN_HEIGHT]
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            vram: vec![0; 32768],
            cgram: vec![0; 256],
            oam: vec![0; 544],
            inidisp: 0x80,
            obsel: 0,
            oamaddl: 0,
            oamaddh: 0,
            oam_addr: 0,
            oam_latch: 0,
            bgmode: 0,
            mosaic: 0,
            bgs: Default::default(),
            bg_ofs_latch: 0,
            m7_latch: 0,
            vmain: 0,
            vmadd: 0,
            vram_prefetch: 0,
            m7sel: 0,
            m7a: 0,
            m7b: 0,
            m7c: 0,
            m7d: 0,
            m7x: 0,
            m7y: 0,
            m7hofs: 0,
            m7vofs: 0,
            mul_result: 0,
            cgadd: 0,
            cg_second: false,
            cg_latch: 0,
            w12sel: 0,
            w34sel: 0,
            wobjsel: 0,
            wh0: 0,
            wh1: 0,
            wh2: 0,
            wh3: 0,
            wbglog: 0,
            wobjlog: 0,
            tm: 0,
            ts: 0,
            tmw: 0,
            tsw: 0,
            cgwsel: 0,
            cgadsub: 0,
            fixed_r: 0,
            fixed_g: 0,
            fixed_b: 0,
            setini: 0,
            h_latch: 0,
            v_latch: 0,
            ophct_flip: false,
            opvct_flip: false,
            stat77: 0x01,
            stat78: 0x01,
            framebuffer: default_fb(),
        }
    }

    pub fn reset(&mut self) {
        self.inidisp = 0x80;
        self.tm = 0;
        self.ts = 0;
        self.bgmode = 0;
        self.stat77 = 0x01;
        self.stat78 = 0x01;
        self.ophct_flip = false;
        self.opvct_flip = false;
    }

    fn vram_inc(&self) -> u16 {
        match self.vmain & 0x03 {
            0 => 1,
            1 => 32,
            _ => 128,
        }
    }

    fn translate_vram_addr(&self, addr: u16) -> usize {
        let a = addr & 0x7FFF;
        let mapped = match (self.vmain >> 2) & 0x03 {
            0 => a,
            1 => (a & 0x7F00) | ((a & 0x00E0) >> 5) | ((a & 0x001F) << 3),
            2 => (a & 0x7E00) | ((a & 0x01C0) >> 6) | ((a & 0x003F) << 3),
            _ => (a & 0x7C00) | ((a & 0x0380) >> 7) | ((a & 0x007F) << 3),
        };
        mapped as usize
    }

    pub fn latch_hv(&mut self, h: u16, v: u16) {
        self.h_latch = h;
        self.v_latch = v;
        self.stat78 |= 0x40;
    }

    pub fn read_reg(&mut self, addr: u16, h: u16, v: u16, open_bus: u8) -> u8 {
        match addr {
            0x2134 => (self.mul_result & 0xFF) as u8,
            0x2135 => ((self.mul_result >> 8) & 0xFF) as u8,
            0x2136 => ((self.mul_result >> 16) & 0xFF) as u8,
            0x2137 => {
                self.latch_hv(h, v);
                open_bus
            }
            0x2138 => {
                let idx = if self.oam_addr >= 0x200 {
                    0x200 | (self.oam_addr & 0x1F)
                } else {
                    self.oam_addr
                } as usize;
                let val = self.oam[idx];
                self.oam_addr = (self.oam_addr + 1) & 0x3FF;
                val
            }
            0x2139 => {
                let val = self.vram_prefetch as u8;
                if (self.vmain & 0x80) == 0 {
                    let idx = self.translate_vram_addr(self.vmadd);
                    self.vram_prefetch = self.vram[idx];
                    self.vmadd = self.vmadd.wrapping_add(self.vram_inc());
                }
                val
            }
            0x213A => {
                let val = (self.vram_prefetch >> 8) as u8;
                if (self.vmain & 0x80) != 0 {
                    let idx = self.translate_vram_addr(self.vmadd);
                    self.vram_prefetch = self.vram[idx];
                    self.vmadd = self.vmadd.wrapping_add(self.vram_inc());
                }
                val
            }
            0x213B => {
                let color = self.cgram[self.cgadd as usize];
                let val = if !self.cg_second {
                    self.cg_second = true;
                    color as u8
                } else {
                    self.cg_second = false;
                    self.cgadd = self.cgadd.wrapping_add(1);
                    ((color >> 8) as u8 & 0x7F) | (open_bus & 0x80)
                };
                val
            }
            0x213C => {
                let val = if !self.ophct_flip {
                    self.ophct_flip = true;
                    self.h_latch as u8
                } else {
                    self.ophct_flip = false;
                    ((self.h_latch >> 8) as u8 & 1) | (open_bus & 0xFE)
                };
                val
            }
            0x213D => {
                let val = if !self.opvct_flip {
                    self.opvct_flip = true;
                    self.v_latch as u8
                } else {
                    self.opvct_flip = false;
                    ((self.v_latch >> 8) as u8 & 1) | (open_bus & 0xFE)
                };
                val
            }
            0x213E => self.stat77,
            0x213F => {
                let v = self.stat78;
                self.stat78 &= !0x40;
                self.ophct_flip = false;
                self.opvct_flip = false;
                v
            }
            _ => open_bus,
        }
    }

    pub fn write_reg(&mut self, addr: u16, val: u8) {
        match addr {
            0x2100 => self.inidisp = val,
            0x2101 => self.obsel = val,
            0x2102 => {
                self.oamaddl = val;
                self.oam_addr = (((self.oamaddh & 1) as u16) << 9) | ((val as u16) << 1);
            }
            0x2103 => {
                self.oamaddh = val;
                self.oam_addr = (((val & 1) as u16) << 9) | ((self.oamaddl as u16) << 1);
            }
            0x2104 => {
                if (self.oam_addr & 1) == 0 {
                    self.oam_latch = val;
                    if self.oam_addr >= 0x200 {
                        let idx = 0x200 | (self.oam_addr as usize & 0x1F);
                        self.oam[idx] = val;
                    }
                } else {
                    if self.oam_addr < 0x200 {
                        let idx = (self.oam_addr as usize) & !1;
                        self.oam[idx] = self.oam_latch;
                        self.oam[idx + 1] = val;
                    } else {
                        let idx = 0x200 | (self.oam_addr as usize & 0x1F);
                        self.oam[idx] = val;
                    }
                }
                self.oam_addr = (self.oam_addr + 1) & 0x3FF;
            }
            0x2105 => {
                self.bgmode = val;
                for i in 0..4 {
                    self.bgs[i].tile_16x16 = (val & (0x10 << i)) != 0;
                }
            }
            0x2106 => {
                self.mosaic = val;
                for i in 0..4 {
                    self.bgs[i].mosaic = (val & (1 << i)) != 0;
                }
            }
            0x2107..=0x210A => {
                let bg = (addr - 0x2107) as usize;
                self.bgs[bg].tilemap_addr = ((val & 0xFC) as u16) << 8;
                self.bgs[bg].tilemap_size = val & 0x03;
            }
            0x210B => {
                self.bgs[0].chr_addr = ((val & 0x0F) as u16) << 12;
                self.bgs[1].chr_addr = ((val >> 4) as u16) << 12;
            }
            0x210C => {
                self.bgs[2].chr_addr = ((val & 0x0F) as u16) << 12;
                self.bgs[3].chr_addr = ((val >> 4) as u16) << 12;
            }
            0x210D => {
                self.m7hofs = (((val as i16) << 8) | (self.m7_latch as i16)) << 3 >> 3;
                self.m7_latch = val;
                self.bgs[0].hofs = ((val as u16) << 8) | ((self.bg_ofs_latch & !7) as u16) | ((self.bgs[0].hofs >> 8) & 7);
                self.bg_ofs_latch = val;
            }
            0x210E => {
                self.m7vofs = (((val as i16) << 8) | (self.m7_latch as i16)) << 3 >> 3;
                self.m7_latch = val;
                self.bgs[0].vofs = ((val as u16) << 8) | (self.bg_ofs_latch as u16);
                self.bg_ofs_latch = val;
            }
            0x210F..=0x2114 => {
                let idx = (addr - 0x210F) as usize;
                let bg = 1 + (idx >> 1);
                if (idx & 1) == 0 {
                    self.bgs[bg].hofs = ((val as u16) << 8) | ((self.bg_ofs_latch & !7) as u16) | ((self.bgs[bg].hofs >> 8) & 7);
                } else {
                    self.bgs[bg].vofs = ((val as u16) << 8) | (self.bg_ofs_latch as u16);
                }
                self.bg_ofs_latch = val;
            }
            0x2115 => self.vmain = val,
            0x2116 => {
                self.vmadd = (self.vmadd & 0xFF00) | (val as u16);
                let idx = self.translate_vram_addr(self.vmadd);
                self.vram_prefetch = self.vram[idx];
            }
            0x2117 => {
                self.vmadd = (self.vmadd & 0x00FF) | ((val as u16) << 8);
                let idx = self.translate_vram_addr(self.vmadd);
                self.vram_prefetch = self.vram[idx];
            }
            0x2118 => {
                let idx = self.translate_vram_addr(self.vmadd);
                self.vram[idx] = (self.vram[idx] & 0xFF00) | (val as u16);
                if (self.vmain & 0x80) == 0 {
                    self.vmadd = self.vmadd.wrapping_add(self.vram_inc());
                }
            }
            0x2119 => {
                let idx = self.translate_vram_addr(self.vmadd);
                self.vram[idx] = (self.vram[idx] & 0x00FF) | ((val as u16) << 8);
                if (self.vmain & 0x80) != 0 {
                    self.vmadd = self.vmadd.wrapping_add(self.vram_inc());
                }
            }
            0x211A => self.m7sel = val,
            0x211B => {
                self.m7a = ((val as i16) << 8) | (self.m7_latch as i16);
                self.m7_latch = val;
                self.mul_result = (self.m7a as i32) * ((self.m7b >> 8) as i32);
            }
            0x211C => {
                self.m7b = ((val as i16) << 8) | (self.m7_latch as i16);
                self.m7_latch = val;
                self.mul_result = (self.m7a as i32) * ((val as i8) as i32);
            }
            0x211D => {
                self.m7c = ((val as i16) << 8) | (self.m7_latch as i16);
                self.m7_latch = val;
            }
            0x211E => {
                self.m7d = ((val as i16) << 8) | (self.m7_latch as i16);
                self.m7_latch = val;
            }
            0x211F => {
                self.m7x = (((val as i16) << 8) | (self.m7_latch as i16)) << 3 >> 3;
                self.m7_latch = val;
            }
            0x2120 => {
                self.m7y = (((val as i16) << 8) | (self.m7_latch as i16)) << 3 >> 3;
                self.m7_latch = val;
            }
            0x2121 => {
                self.cgadd = val;
                self.cg_second = false;
            }
            0x2122 => {
                if !self.cg_second {
                    self.cg_latch = val;
                    self.cg_second = true;
                } else {
                    self.cgram[self.cgadd as usize] = (((val & 0x7F) as u16) << 8) | (self.cg_latch as u16);
                    self.cgadd = self.cgadd.wrapping_add(1);
                    self.cg_second = false;
                }
            }
            0x2123 => self.w12sel = val,
            0x2124 => self.w34sel = val,
            0x2125 => self.wobjsel = val,
            0x2126 => self.wh0 = val,
            0x2127 => self.wh1 = val,
            0x2128 => self.wh2 = val,
            0x2129 => self.wh3 = val,
            0x212A => self.wbglog = val,
            0x212B => self.wobjlog = val,
            0x212C => self.tm = val,
            0x212D => self.ts = val,
            0x212E => self.tmw = val,
            0x212F => self.tsw = val,
            0x2130 => self.cgwsel = val,
            0x2131 => self.cgadsub = val,
            0x2132 => {
                let c = val & 0x1F;
                if (val & 0x20) != 0 { self.fixed_r = c; }
                if (val & 0x40) != 0 { self.fixed_g = c; }
                if (val & 0x80) != 0 { self.fixed_b = c; }
            }
            0x2133 => self.setini = val,
            _ => {}
        }
    }

    pub fn render_scanline(&mut self, y: u16) {
        if y == 0 || y as usize > SCREEN_HEIGHT {
            return;
        }
        if y == 1 {
            self.stat77 &= !0xC0;
        }
        let row_off = (y as usize - 1) * SCREEN_WIDTH;
        if (self.inidisp & 0x80) != 0 {
            self.framebuffer[row_off..row_off + SCREEN_WIDTH].fill(0);
            return;
        }

        let brightness = (self.inidisp & 0x0F) as u32;
        let mode = self.bgmode & 0x07;

        // Pre-evaluate sprites for this scanline
        let mut obj_pix = [(0u8, 0u8); SCREEN_WIDTH]; // (color_idx, priority)
        if ((self.tm | self.ts) & 0x10) != 0 {
            self.eval_sprites_line(y as i32, &mut obj_pix);
        }

        for x in 0..SCREEN_WIDTH {
            let (main_col, main_layer) = self.sample_screen(mode, x, y as usize, self.tm, self.tmw, &obj_pix);
            let mut r = (main_col & 0x1F) as i32;
            let mut g = ((main_col >> 5) & 0x1F) as i32;
            let mut b = ((main_col >> 10) & 0x1F) as i32;

            let color_win = self.eval_layer_window(x, 5);
            let clip_black = match (self.cgwsel >> 6) & 0x03 {
                0 => false,
                1 => !color_win,
                2 => color_win,
                _ => true,
            };
            if clip_black {
                r = 0;
                g = 0;
                b = 0;
            }

            // Color math
            let math_enable = match (self.cgwsel >> 4) & 0x03 {
                0 => true,
                1 => color_win,
                2 => !color_win,
                _ => false,
            };
            let obj_math_ok = main_layer != 4 || obj_pix[x].0 >= 0xC0;
            let layer_mask = 1u8 << main_layer;
            if math_enable && obj_math_ok && (self.cgadsub & layer_mask) != 0 {
                let mut sub_backdrop = true;
                let sub_col = if (self.cgwsel & 0x02) != 0 {
                    let (sc, sub_layer) = self.sample_screen(mode, x, y as usize, self.ts, self.tsw, &obj_pix);
                    if sub_layer == 5 {
                        (self.fixed_r as u16) | ((self.fixed_g as u16) << 5) | ((self.fixed_b as u16) << 10)
                    } else {
                        sub_backdrop = false;
                        sc
                    }
                } else {
                    (self.fixed_r as u16) | ((self.fixed_g as u16) << 5) | ((self.fixed_b as u16) << 10)
                };
                let sr = (sub_col & 0x1F) as i32;
                let sg = ((sub_col >> 5) & 0x1F) as i32;
                let sb = ((sub_col >> 10) & 0x1F) as i32;
                if (self.cgadsub & 0x80) != 0 {
                    r -= sr;
                    g -= sg;
                    b -= sb;
                } else {
                    r += sr;
                    g += sg;
                    b += sb;
                }
                if (self.cgadsub & 0x40) != 0 && !clip_black && !((self.cgwsel & 0x02) != 0 && sub_backdrop) {
                    r >>= 1;
                    g >>= 1;
                    b >>= 1;
                }
                r = r.clamp(0, 31);
                g = g.clamp(0, 31);
                b = b.clamp(0, 31);
            }

            let rr = (((r as u32) * brightness / 15) << 3) & 0xFF;
            let gg = (((g as u32) * brightness / 15) << 3) & 0xFF;
            let bb = (((b as u32) * brightness / 15) << 3) & 0xFF;
            self.framebuffer[row_off + x] = (rr << 16) | (gg << 8) | bb;
        }
    }

    fn eval_layer_window(&self, x: usize, layer: usize) -> bool {
        let sel = match layer {
            0 => self.w12sel & 0x0F,
            1 => self.w12sel >> 4,
            2 => self.w34sel & 0x0F,
            3 => self.w34sel >> 4,
            4 => self.wobjsel & 0x0F,
            5 => self.wobjsel >> 4,
            _ => 0,
        };
        let w1_en = (sel & 0x02) != 0;
        let w2_en = (sel & 0x08) != 0;
        if !w1_en && !w2_en {
            return false;
        }
        let px = x as u8;
        let w1 = (px >= self.wh0 && px <= self.wh1) ^ ((sel & 0x01) != 0);
        let w2 = (px >= self.wh2 && px <= self.wh3) ^ ((sel & 0x04) != 0);
        if w1_en && !w2_en {
            return w1;
        }
        if !w1_en && w2_en {
            return w2;
        }
        let logic = match layer {
            0..=3 => (self.wbglog >> (layer * 2)) & 0x03,
            4 => self.wobjlog & 0x03,
            5 => (self.wobjlog >> 2) & 0x03,
            _ => 0,
        };
        match logic {
            0 => w1 || w2,
            1 => w1 && w2,
            2 => w1 ^ w2,
            _ => !(w1 ^ w2),
        }
    }

    fn sample_screen(
        &self,
        mode: u8,
        x: usize,
        y: usize,
        mask: u8,
        win_mask: u8,
        obj_pix: &[(u8, u8); SCREEN_WIDTH],
    ) -> (u16, usize) {
        let obj_masked = (win_mask & 0x10) != 0 && self.eval_layer_window(x, 4);
        let (obj_c, obj_prio) = if (mask & 0x10) != 0 && !obj_masked { obj_pix[x] } else { (0, 0) };

        if mode == 7 {
            let extbg = (self.setini & 0x40) != 0;
            let bg1_masked = (win_mask & 0x01) != 0 && self.eval_layer_window(x, 0);
            let bg2_masked = (win_mask & 0x02) != 0 && self.eval_layer_window(x, 1);
            let m7_c = if ((mask & 0x01) != 0 && !bg1_masked) || (extbg && (mask & 0x02) != 0 && !bg2_masked) {
                self.sample_mode7(x as i32, y as i32)
            } else {
                0
            };
            let bg2_c = if extbg && (mask & 0x02) != 0 && !bg2_masked { m7_c & 0x7F } else { 0 };
            let bg2_hi = (m7_c & 0x80) != 0;

            if obj_c != 0 && obj_prio >= 3 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bg2_c != 0 && bg2_hi {
                return (self.cgram[bg2_c as usize], 1);
            }
            if obj_c != 0 && obj_prio >= 2 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bg2_c != 0 && !bg2_hi {
                return (self.cgram[bg2_c as usize], 1);
            }
            if obj_c != 0 && obj_prio >= 1 {
                return (self.cgram[obj_c as usize], 4);
            }
            if (mask & 0x01) != 0 && !bg1_masked && m7_c != 0 {
                let col = if (self.cgwsel & 0x01) != 0 {
                    Self::direct_color(m7_c)
                } else {
                    self.cgram[m7_c as usize]
                };
                return (col, 0);
            }
            if obj_c != 0 {
                return (self.cgram[obj_c as usize], 4);
            }
            return (self.cgram[0], 5);
        }

        // Priority resolver across BG1..4 and OBJ
        let bg_bpp = match mode {
            0 => [2, 2, 2, 2],
            1 => [4, 4, 2, 0],
            2 => [4, 4, 0, 0],
            3 => [8, 4, 0, 0],
            4 => [8, 2, 0, 0],
            5 => [4, 2, 0, 0],
            6 => [4, 0, 0, 0],
            _ => [0, 0, 0, 0],
        };

        let mut bgs = [(0u8, false, 0u8); 4];
        for i in 0..4 {
            let masked = (win_mask & (1 << i)) != 0 && self.eval_layer_window(x, i);
            if bg_bpp[i] > 0 && (mask & (1 << i)) != 0 && !masked {
                bgs[i] = self.sample_bg(i, bg_bpp[i], x, y, mode);
            }
        }

        if matches!(mode, 2 | 3 | 4 | 5) {
            let bg1_col = |c: u8, pal: u8| -> u16 {
                if matches!(mode, 3 | 4) && (self.cgwsel & 0x01) != 0 {
                    Self::direct_color_bg(c, pal)
                } else {
                    self.cgram[c as usize]
                }
            };
            if obj_c != 0 && obj_prio == 3 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bgs[0].0 != 0 && bgs[0].1 {
                return (bg1_col(bgs[0].0, bgs[0].2), 0);
            }
            if obj_c != 0 && obj_prio == 2 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bgs[1].0 != 0 && bgs[1].1 {
                return (self.cgram[bgs[1].0 as usize], 1);
            }
            if obj_c != 0 && obj_prio == 1 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bgs[0].0 != 0 {
                return (bg1_col(bgs[0].0, bgs[0].2), 0);
            }
            if obj_c != 0 {
                return (self.cgram[obj_c as usize], 4);
            }
            if bgs[1].0 != 0 {
                return (self.cgram[bgs[1].0 as usize], 1);
            }
            return (self.cgram[0], 5);
        }

        let bg3_top = mode == 1 && (self.bgmode & 0x08) != 0;
        if bg3_top && bgs[2].0 != 0 && bgs[2].1 {
            return (self.cgram[bgs[2].0 as usize], 2);
        }
        if obj_c != 0 && obj_prio == 3 {
            return (self.cgram[obj_c as usize], 4);
        }
        if bgs[0].0 != 0 && bgs[0].1 {
            return (self.cgram[bgs[0].0 as usize], 0);
        }
        if bgs[1].0 != 0 && bgs[1].1 {
            return (self.cgram[bgs[1].0 as usize], 1);
        }
        if obj_c != 0 && obj_prio == 2 {
            return (self.cgram[obj_c as usize], 4);
        }
        if bgs[0].0 != 0 && !bgs[0].1 {
            return (self.cgram[bgs[0].0 as usize], 0);
        }
        if bgs[1].0 != 0 && !bgs[1].1 {
            return (self.cgram[bgs[1].0 as usize], 1);
        }
        if obj_c != 0 && obj_prio == 1 {
            return (self.cgram[obj_c as usize], 4);
        }
        if bgs[2].0 != 0 && bgs[2].1 {
            return (self.cgram[bgs[2].0 as usize], 2);
        }
        if bgs[3].0 != 0 && bgs[3].1 {
            return (self.cgram[bgs[3].0 as usize], 3);
        }
        if obj_c != 0 {
            return (self.cgram[obj_c as usize], 4);
        }
        if bgs[2].0 != 0 {
            return (self.cgram[bgs[2].0 as usize], 2);
        }
        if bgs[3].0 != 0 {
            return (self.cgram[bgs[3].0 as usize], 3);
        }
        (self.cgram[0], 5)
    }

    #[inline]
    fn direct_color(c: u8) -> u16 {
        Self::direct_color_bg(c, 0)
    }

    #[inline]
    fn direct_color_bg(c: u8, pal: u8) -> u16 {
        let r = (((c & 0x07) as u16) << 2) | (((pal & 0x01) as u16) << 1);
        let g = ((((c >> 3) & 0x07) as u16) << 2) | ((pal & 0x02) as u16);
        let b = ((((c >> 6) & 0x03) as u16) << 3) | ((pal & 0x04) as u16);
        (b << 10) | (g << 5) | r
    }

    fn sample_bg(&self, bg: usize, bpp: u8, x: usize, y: usize, mode: u8) -> (u8, bool, u8) {
        let layer = &self.bgs[bg];
        let mos = (self.mosaic >> 4) as usize + 1;
        let mx = if layer.mosaic && mos > 1 { (x / mos) * mos } else { x };
        let my = if layer.mosaic && mos > 1 { (y.saturating_sub(1) / mos) * mos + 1 } else { y };
        let sx = (mx + (layer.hofs as usize)) & 0x3FF;
        let sy = (my + (layer.vofs as usize)) & 0x3FF;

        let tile_size = if layer.tile_16x16 { 16 } else { 8 };
        let tx = sx / tile_size;
        let ty = sy / tile_size;

        let mut tm_addr = layer.tilemap_addr as usize + ((ty & 31) * 32 + (tx & 31));
        match layer.tilemap_size {
            1 => {
                if (tx & 32) != 0 {
                    tm_addr += 1024;
                }
            }
            2 => {
                if (ty & 32) != 0 {
                    tm_addr += 1024;
                }
            }
            3 => {
                if (tx & 32) != 0 {
                    tm_addr += 1024;
                }
                if (ty & 32) != 0 {
                    tm_addr += 2048;
                }
            }
            _ => {}
        }

        let entry = self.vram[tm_addr & 0x7FFF];
        let mut tile_num = (entry & 0x03FF) as usize;
        let pal = ((entry >> 10) & 0x07) as u8;
        let prio = (entry & 0x2000) != 0;
        let hflip = (entry & 0x4000) != 0;
        let vflip = (entry & 0x8000) != 0;

        let mut px = sx % tile_size;
        let mut py = sy % tile_size;
        if hflip {
            px = tile_size - 1 - px;
        }
        if vflip {
            py = tile_size - 1 - py;
        }
        if layer.tile_16x16 {
            if px >= 8 {
                tile_num += 1;
                px -= 8;
            }
            if py >= 8 {
                tile_num += 16;
                py -= 8;
            }
        }

        let words_per_tile = (bpp as usize) * 4;
        let tile_base = (layer.chr_addr as usize) + tile_num * words_per_tile;
        let bit = 7 - px;

        let mut color = 0u8;
        for plane in 0..(bpp / 2) as usize {
            let word = self.vram[(tile_base + plane * 8 + py) & 0x7FFF];
            let lo = ((word as u8) >> bit) & 1;
            let hi = (((word >> 8) as u8) >> bit) & 1;
            color |= (lo << (plane * 2)) | (hi << (plane * 2 + 1));
        }

        if color == 0 {
            return (0, prio, pal);
        }

        let final_idx = match (mode, bpp) {
            (0, _) => ((bg as u8) << 5) | (pal << 2) | color,
            (_, 8) => color,
            (_, 4) => (pal << 4) | color,
            (_, 2) => (pal << 2) | color,
            _ => color,
        };
        (final_idx, prio, pal)
    }

    fn sample_mode7(&self, x: i32, y: i32) -> u8 {
        let mos = (self.mosaic >> 4) as i32 + 1;
        let x = if self.bgs[0].mosaic && mos > 1 { (x / mos) * mos } else { x };
        let y = if self.bgs[0].mosaic && mos > 1 { ((y - 1).max(0) / mos) * mos + 1 } else { y };
        let hofs = self.m7hofs as i32;
        let vofs = self.m7vofs as i32;
        let cx = self.m7x as i32;
        let cy = self.m7y as i32;
        let sx = if (self.m7sel & 0x01) != 0 { 255 - x } else { x };
        let sy = if (self.m7sel & 0x02) != 0 { 255 - y } else { y };

        let dx = (((hofs - cx) << 19) >> 19) + sx;
        let dy = (((vofs - cy) << 19) >> 19) + sy;

        let vx = ((self.m7a as i32) * dx + (self.m7b as i32) * dy + (cx << 8)) >> 8;
        let vy = ((self.m7c as i32) * dx + (self.m7d as i32) * dy + (cy << 8)) >> 8;

        if (self.m7sel & 0x80) != 0 && (!(0..1024).contains(&vx) || !(0..1024).contains(&vy)) {
            if (self.m7sel & 0x40) != 0 {
                let tile = (self.vram[0] & 0xFF) as usize;
                let tx = (vx as usize) & 7;
                let ty = (vy as usize) & 7;
                return (self.vram[(tile * 64 + ty * 8 + tx) & 0x7FFF] >> 8) as u8;
            }
            return 0;
        }

        let wx = (vx as usize) & 1023;
        let wy = (vy as usize) & 1023;
        let tile = (self.vram[((wy >> 3) * 128 + (wx >> 3)) & 0x7FFF] & 0xFF) as usize;
        (self.vram[(tile * 64 + (wy & 7) * 8 + (wx & 7)) & 0x7FFF] >> 8) as u8
    }

    fn eval_sprites_line(&mut self, y: i32, out: &mut [(u8, u8); SCREEN_WIDTH]) {
        let size_table: [(i32, i32); 8] = [
            (8, 16), (8, 32), (8, 64), (16, 32),
            (16, 64), (32, 64), (16, 32), (16, 32),
        ];
        let (small_sz, large_sz) = size_table[((self.obsel >> 5) & 7) as usize];
        let base_addr = ((self.obsel & 0x07) as usize) << 13;
        let name_gap = (((self.obsel >> 3) & 0x03) as usize + 1) << 12;

        let mut count = 0;
        let start = if (self.oamaddh & 0x80) != 0 {
            ((self.oamaddl & 0xFE) >> 1) as usize
        } else {
            0
        };
        for step in 0..128 {
            let i = (start + step) & 127;
            let b = i * 4;
            let hi_byte = self.oam[0x200 + (i >> 2)];
            let hi_bits = (hi_byte >> ((i & 3) * 2)) & 0x03;
            let large = (hi_bits & 2) != 0;
            let sz = if large { large_sz } else { small_sz };

            let mut sx = self.oam[b] as i32;
            if (hi_bits & 1) != 0 {
                sx -= 256;
            }
            let sy = self.oam[b + 1] as i32;
            let row = (y - 1 - sy).rem_euclid(256);
            if row >= sz {
                continue;
            }
            if count >= 32 {
                self.stat77 |= 0x40;
                break;
            }
            count += 1;

            let tile = self.oam[b + 2] as usize;
            let attr = self.oam[b + 3];
            let name_tbl = (attr & 0x01) != 0;
            let pal = ((attr >> 1) & 0x07) + 8;
            let prio = (attr >> 4) & 0x03;
            let hflip = (attr & 0x40) != 0;
            let vflip = (attr & 0x80) != 0;

            let py = if vflip { sz - 1 - row } else { row } as usize;
            for dx in 0..sz {
                let screen_x = sx + dx;
                if !(0..SCREEN_WIDTH as i32).contains(&screen_x) {
                    continue;
                }
                if out[screen_x as usize].0 != 0 {
                    continue;
                }
                let px = if hflip { sz - 1 - dx } else { dx } as usize;
                let tx = ((tile & 0x0F) + (px >> 3)) & 0x0F;
                let ty = ((tile >> 4) + (py >> 3)) & 0x0F;
                let t_idx = (ty << 4) | tx;
                let addr = base_addr + (if name_tbl { name_gap } else { 0 }) + t_idx * 16;
                let bit = 7 - (px & 7);
                let y_in_tile = py & 7;
                let w0 = self.vram[(addr + y_in_tile) & 0x7FFF];
                let w1 = self.vram[(addr + 8 + y_in_tile) & 0x7FFF];
                let c = (((w0 as u8) >> bit) & 1)
                    | ((((w0 >> 8) as u8 >> bit) & 1) << 1)
                    | (((w1 as u8 >> bit) & 1) << 2)
                    | ((((w1 >> 8) as u8 >> bit) & 1) << 3);
                if c != 0 {
                    out[screen_x as usize] = ((pal << 4) | c, prio);
                }
            }
        }
    }
}

