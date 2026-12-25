use serde::{Deserialize, Serialize};

use crate::cartridge::{Cartridge, Mirroring};

pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_HEIGHT: usize = 240;

#[rustfmt::skip]
const NTSC_PALETTE: [u32; 64] = [
    0x666666, 0x002A88, 0x1412A7, 0x3B00A4, 0x5C007E, 0x6E0040, 0x6C0600, 0x561D00,
    0x333500, 0x0B4800, 0x005200, 0x004F08, 0x00404D, 0x000000, 0x000000, 0x000000,
    0xADADAD, 0x155FD9, 0x4240FF, 0x7527FE, 0xA01ACC, 0xB71E7B, 0xB53120, 0x994E00,
    0x6B6D00, 0x388700, 0x0C9300, 0x008F32, 0x007C8D, 0x000000, 0x000000, 0x000000,
    0xFFFEFF, 0x64B0FF, 0x9290FF, 0xC676FF, 0xF36AFF, 0xFE6ECC, 0xFE8170, 0xEA9E22,
    0xBCBE00, 0x88D800, 0x5CE430, 0x45E082, 0x48CDDE, 0x4F4F4F, 0x000000, 0x000000,
    0xFFFEFF, 0xC0DFFF, 0xD3D2FF, 0xE8C8FF, 0xFBC2FF, 0xFEC4EA, 0xFECCC5, 0xF7D8A5,
    0xE4E594, 0xCFEF96, 0xBDF4AB, 0xB3F3CC, 0xB5EBF2, 0xB8B8B8, 0x000000, 0x000000,
];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct SpriteSlot {
    x: u8,
    attr: u8,
    lo: u8,
    hi: u8,
    is_sprite0: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Ppu {
    // VRAM: 2KB nametables (4KB max for four-screen) + 32B palette + 256B OAM
    pub vram: Vec<u8>,
    pub palette: [u8; 32],
    pub oam: Vec<u8>,

    // Control / Mask / Status
    pub ctrl: u8,   // $2000
    pub mask: u8,   // $2001
    pub status: u8, // $2002
    pub oam_addr: u8,

    // Loopy scrolling registers
    pub v: u16,
    pub t: u16,
    pub fine_x: u8,
    pub w: bool,

    pub data_buf: u8,
    pub open_bus: u8,

    // Timing
    pub scanline: u16,
    pub dot: u16,
    pub frame: u64,
    pub nmi_line: bool,
    pub nmi_pending: bool,
    suppress_vbl: bool,

    // Background shift pipeline
    bg_nt: u8,
    bg_at: u8,
    bg_lo: u8,
    bg_hi: u8,
    shifter_lo: u16,
    shifter_hi: u16,
    shifter_at_lo: u16,
    shifter_at_hi: u16,

    // Sprite pipeline
    sprites: [SpriteSlot; 8],
    sprite_count: u8,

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
            vram: vec![0; 4096],
            palette: [0; 32],
            oam: vec![0; 256],
            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,
            v: 0,
            t: 0,
            fine_x: 0,
            w: false,
            data_buf: 0,
            open_bus: 0,
            scanline: 0,
            dot: 0,
            frame: 0,
            nmi_line: false,
            nmi_pending: false,
            suppress_vbl: false,
            bg_nt: 0,
            bg_at: 0,
            bg_lo: 0,
            bg_hi: 0,
            shifter_lo: 0,
            shifter_hi: 0,
            shifter_at_lo: 0,
            shifter_at_hi: 0,
            sprites: [SpriteSlot::default(); 8],
            sprite_count: 0,
            framebuffer: default_fb(),
        }
    }

    pub fn reset(&mut self) {
        self.ctrl = 0;
        self.mask = 0;
        self.w = false;
        self.data_buf = 0;
        self.scanline = 0;
        self.dot = 0;
        self.nmi_line = false;
        self.nmi_pending = false;
        self.suppress_vbl = false;
    }

    #[inline]
    fn rendering_enabled(&self) -> bool {
        (self.mask & 0x18) != 0
    }

    fn update_nmi(&mut self) {
        let new_nmi = (self.ctrl & 0x80) != 0 && (self.status & 0x80) != 0;
        if new_nmi && !self.nmi_line {
            self.nmi_pending = true;
        }
        self.nmi_line = new_nmi;
    }

    fn mirror_nametable(&self, addr: u16, mirroring: Mirroring) -> usize {
        let a = (addr as usize) & 0x0FFF;
        let table = a >> 10;
        let offset = a & 0x03FF;
        let mapped_table = match mirroring {
            Mirroring::Horizontal => match table {
                0 | 1 => 0,
                _ => 1,
            },
            Mirroring::Vertical => table & 1,
            Mirroring::SingleScreenLower => 0,
            Mirroring::SingleScreenUpper => 1,
            Mirroring::FourScreen => table,
        };
        mapped_table * 1024 + offset
    }

    fn read_palette(&self, addr: u16) -> u8 {
        let mut idx = (addr as usize) & 0x1F;
        if idx >= 16 && (idx & 3) == 0 {
            idx -= 16;
        }
        let val = self.palette[idx];
        if (self.mask & 0x01) != 0 {
            val & 0x30
        } else {
            val & 0x3F
        }
    }

    fn write_palette(&mut self, addr: u16, val: u8) {
        let mut idx = (addr as usize) & 0x1F;
        if idx >= 16 && (idx & 3) == 0 {
            idx -= 16;
        }
        self.palette[idx] = val & 0x3F;
    }

    fn ppu_read(&mut self, addr: u16, cart: &mut Cartridge) -> u8 {
        let a = addr & 0x3FFF;
        match a {
            0x0000..=0x1FFF => cart.ppu_read(a),
            0x2000..=0x3EFF => {
                let idx = self.mirror_nametable(a, cart.mirroring);
                self.vram[idx]
            }
            0x3F00..=0x3FFF => self.read_palette(a),
            _ => 0,
        }
    }

    fn ppu_write(&mut self, addr: u16, val: u8, cart: &mut Cartridge) {
        let a = addr & 0x3FFF;
        match a {
            0x0000..=0x1FFF => cart.ppu_write(a, val),
            0x2000..=0x3EFF => {
                let idx = self.mirror_nametable(a, cart.mirroring);
                self.vram[idx] = val;
            }
            0x3F00..=0x3FFF => self.write_palette(a, val),
            _ => {}
        }
    }

    pub fn cpu_read(&mut self, reg: u16, cart: &mut Cartridge) -> u8 {
        match reg & 7 {
            0x02 => {
                let res = (self.status & 0xE0) | (self.open_bus & 0x1F);
                self.status &= !0x80;
                if self.scanline == 241 && self.dot == 0 {
                    self.suppress_vbl = true;
                }
                self.w = false;
                self.update_nmi();
                self.open_bus = res;
                res
            }
            0x04 => {
                let val = self.oam[self.oam_addr as usize];
                self.open_bus = val;
                val
            }
            0x07 => {
                let addr = self.v & 0x3FFF;
                let mut val = self.ppu_read(addr, cart);
                let out = if addr >= 0x3F00 {
                    // Palette reads return immediately, buffer gets underlying nametable byte
                    let nt_idx = self.mirror_nametable(addr, cart.mirroring);
                    self.data_buf = self.vram[nt_idx];
                    val = (self.open_bus & 0xC0) | (val & 0x3F);
                    val
                } else {
                    let prev = self.data_buf;
                    self.data_buf = val;
                    prev
                };
                self.v = self.v.wrapping_add(if (self.ctrl & 0x04) != 0 { 32 } else { 1 }) & 0x7FFF;
                self.open_bus = out;
                out
            }
            _ => self.open_bus,
        }
    }

    pub fn cpu_write(&mut self, reg: u16, val: u8, cart: &mut Cartridge) {
        self.open_bus = val;
        match reg & 7 {
            0x00 => {
                self.ctrl = val;
                self.t = (self.t & 0x73FF) | (((val as u16) & 0x03) << 10);
                self.update_nmi();
            }
            0x01 => {
                self.mask = val;
            }
            0x03 => {
                self.oam_addr = val;
            }
            0x04 => {
                self.oam[self.oam_addr as usize] = val;
                self.oam_addr = self.oam_addr.wrapping_add(1);
            }
            0x05 => {
                if !self.w {
                    self.fine_x = val & 0x07;
                    self.t = (self.t & 0x7FE0) | ((val as u16) >> 3);
                    self.w = true;
                } else {
                    self.t = (self.t & 0x0C1F)
                        | (((val as u16) & 0x07) << 12)
                        | (((val as u16) & 0xF8) << 2);
                    self.w = false;
                }
            }
            0x06 => {
                if !self.w {
                    self.t = (self.t & 0x00FF) | (((val as u16) & 0x3F) << 8);
                    self.w = true;
                } else {
                    self.t = (self.t & 0x7F00) | (val as u16);
                    self.v = self.t;
                    // Notify MMC3 of manual PPU address change
                    let _ = self.ppu_read(self.v, cart);
                    self.w = false;
                }
            }
            0x07 => {
                let addr = self.v & 0x3FFF;
                self.ppu_write(addr, val, cart);
                self.v = self.v.wrapping_add(if (self.ctrl & 0x04) != 0 { 32 } else { 1 }) & 0x7FFF;
            }
            _ => {}
        }
    }

    #[inline]
    fn inc_x(&mut self) {
        if (self.v & 0x001F) == 31 {
            self.v &= !0x001F;
            self.v ^= 0x0400;
        } else {
            self.v += 1;
        }
    }

    #[inline]
    fn inc_y(&mut self) {
        if (self.v & 0x7000) != 0x7000 {
            self.v += 0x1000;
        } else {
            self.v &= !0x7000;
            let mut y = (self.v & 0x03E0) >> 5;
            if y == 29 {
                y = 0;
                self.v ^= 0x0800;
            } else if y == 31 {
                y = 0;
            } else {
                y += 1;
            }
            self.v = (self.v & !0x03E0) | (y << 5);
        }
    }

    #[inline]
    fn copy_x(&mut self) {
        self.v = (self.v & !0x041F) | (self.t & 0x041F);
    }

    #[inline]
    fn copy_y(&mut self) {
        self.v = (self.v & !0x7BE0) | (self.t & 0x7BE0);
    }

    #[inline]
    fn reload_shifters(&mut self) {
        self.shifter_lo = (self.shifter_lo & 0xFF00) | (self.bg_lo as u16);
        self.shifter_hi = (self.shifter_hi & 0xFF00) | (self.bg_hi as u16);
        let at_lo = if (self.bg_at & 0x01) != 0 { 0xFF } else { 0x00 };
        let at_hi = if (self.bg_at & 0x02) != 0 { 0xFF } else { 0x00 };
        self.shifter_at_lo = (self.shifter_at_lo & 0xFF00) | at_lo;
        self.shifter_at_hi = (self.shifter_at_hi & 0xFF00) | at_hi;
    }

    #[inline]
    fn shift_bg(&mut self) {
        self.shifter_lo <<= 1;
        self.shifter_hi <<= 1;
        self.shifter_at_lo <<= 1;
        self.shifter_at_hi <<= 1;
    }

    fn evaluate_sprites(&mut self, next_scanline: u16, cart: &mut Cartridge) {
        let sprite_h: u16 = if (self.ctrl & 0x20) != 0 { 16 } else { 8 };
        let mut count = 0usize;
        let mut overflow = false;

        for i in 0..64 {
            let base = i * 4;
            let sy = self.oam[base] as u16;
            if next_scanline >= sy && next_scanline < sy + sprite_h {
                if count < 8 {
                    let tile = self.oam[base + 1];
                    let attr = self.oam[base + 2];
                    let sx = self.oam[base + 3];
                    let mut row = next_scanline - sy;
                    if (attr & 0x80) != 0 {
                        row = sprite_h - 1 - row;
                    }
                    let addr = if sprite_h == 16 {
                        let table = ((tile & 1) as u16) << 12;
                        let tile_idx = (tile & 0xFE) as u16 + if row >= 8 { 1 } else { 0 };
                        table | (tile_idx << 4) | (row & 7)
                    } else {
                        let table = if (self.ctrl & 0x08) != 0 { 0x1000 } else { 0 };
                        table | ((tile as u16) << 4) | row
                    };

                    let mut lo = self.ppu_read(addr, cart);
                    let mut hi = self.ppu_read(addr + 8, cart);
                    if (attr & 0x40) != 0 {
                        lo = lo.reverse_bits();
                        hi = hi.reverse_bits();
                    }
                    self.sprites[count] = SpriteSlot {
                        x: sx,
                        attr,
                        lo,
                        hi,
                        is_sprite0: i == 0,
                    };
                    count += 1;
                } else {
                    overflow = true;
                    break;
                }
            }
        }
        if overflow {
            self.status |= 0x20;
        }
        self.sprite_count = count as u8;
    }

    /// Advance the PPU by one dot (1/3 CPU cycle). Returns true if a frame just completed.
    pub fn tick(&mut self, cart: &mut Cartridge) -> bool {
        cart.tick_ppu_cycle();

        let rendering = self.rendering_enabled();
        let visible_line = self.scanline < 240;
        let pre_render = self.scanline == 261;

        if visible_line || pre_render {
            // Background fetches & shifting
            if (1..=256).contains(&self.dot) || (321..=336).contains(&self.dot) {
                if rendering {
                    match self.dot & 7 {
                        1 => {
                            self.reload_shifters();
                            let addr = 0x2000 | (self.v & 0x0FFF);
                            self.bg_nt = self.ppu_read(addr, cart);
                        }
                        3 => {
                            let addr = 0x23C0
                                | (self.v & 0x0C00)
                                | ((self.v >> 4) & 0x38)
                                | ((self.v >> 2) & 0x07);
                            let at = self.ppu_read(addr, cart);
                            let shift = ((self.v >> 4) & 4) | (self.v & 2);
                            self.bg_at = (at >> shift) & 0x03;
                        }
                        5 => {
                            let base = if (self.ctrl & 0x10) != 0 { 0x1000 } else { 0 };
                            let fine_y = (self.v >> 12) & 7;
                            let addr = base | ((self.bg_nt as u16) << 4) | fine_y;
                            self.bg_lo = self.ppu_read(addr, cart);
                        }
                        7 => {
                            let base = if (self.ctrl & 0x10) != 0 { 0x1000 } else { 0 };
                            let fine_y = (self.v >> 12) & 7;
                            let addr = base | ((self.bg_nt as u16) << 4) | fine_y | 8;
                            self.bg_hi = self.ppu_read(addr, cart);
                        }
                        0 => {
                            self.inc_x();
                        }
                        _ => {}
                    }
                }
            }

            if rendering && self.dot == 256 {
                self.inc_y();
            }

            if rendering && self.dot == 257 {
                self.reload_shifters();
                self.copy_x();
                if visible_line {
                    self.evaluate_sprites(self.scanline + 1, cart);
                } else {
                    self.evaluate_sprites(0, cart);
                }
            }

            if pre_render && rendering && (280..=304).contains(&self.dot) {
                self.copy_y();
            }

            // Render pixel at visible scanlines, dots 1..=256
            if visible_line && (1..=256).contains(&self.dot) {
                let x = (self.dot - 1) as usize;
                let y = self.scanline as usize;

                let mut bg_pixel = 0u8;
                let mut bg_pal = 0u8;
                if (self.mask & 0x08) != 0 && (x >= 8 || (self.mask & 0x02) != 0) {
                    let bit = 15 - self.fine_x;
                    let p0 = ((self.shifter_lo >> bit) & 1) as u8;
                    let p1 = ((self.shifter_hi >> bit) & 1) as u8;
                    bg_pixel = (p1 << 1) | p0;
                    if bg_pixel != 0 {
                        let a0 = ((self.shifter_at_lo >> bit) & 1) as u8;
                        let a1 = ((self.shifter_at_hi >> bit) & 1) as u8;
                        bg_pal = (a1 << 1) | a0;
                    }
                }

                let mut sp_pixel = 0u8;
                let mut sp_pal = 0u8;
                let mut sp_prio = false;
                let mut sp_is_zero = false;
                if (self.mask & 0x10) != 0 && (x >= 8 || (self.mask & 0x04) != 0) {
                    for i in 0..(self.sprite_count as usize) {
                        let s = self.sprites[i];
                        let sx = s.x as usize;
                        if x >= sx && x < sx + 8 {
                            let bit = 7 - (x - sx);
                            let p0 = (s.lo >> bit) & 1;
                            let p1 = (s.hi >> bit) & 1;
                            let pix = (p1 << 1) | p0;
                            if pix != 0 {
                                sp_pixel = pix;
                                sp_pal = (s.attr & 0x03) + 4;
                                sp_prio = (s.attr & 0x20) == 0;
                                sp_is_zero = s.is_sprite0;
                                break;
                            }
                        }
                    }
                }

                if bg_pixel != 0 && sp_pixel != 0 && sp_is_zero && x < 255 {
                    self.status |= 0x40; // Sprite 0 hit
                }

                let (final_pal, final_pix) = match (bg_pixel, sp_pixel) {
                    (0, 0) => (0, 0),
                    (0, _) => (sp_pal, sp_pixel),
                    (_, 0) => (bg_pal, bg_pixel),
                    (_, _) => {
                        if sp_prio {
                            (sp_pal, sp_pixel)
                        } else {
                            (bg_pal, bg_pixel)
                        }
                    }
                };

                let color_idx = if final_pix == 0 {
                    self.read_palette(0x3F00)
                } else {
                    self.read_palette(0x3F00 | ((final_pal as u16) << 2) | (final_pix as u16))
                };
                let rgb = self.apply_emphasis(NTSC_PALETTE[(color_idx & 0x3F) as usize]);
                self.framebuffer[y * SCREEN_WIDTH + x] = rgb;
            }

            if rendering && ((1..=256).contains(&self.dot) || (321..=336).contains(&self.dot)) {
                self.shift_bg();
            }
        }

        // VBlank set / clear
        if self.scanline == 241 && self.dot == 1 {
            if !self.suppress_vbl {
                self.status |= 0x80;
                self.update_nmi();
            }
            self.suppress_vbl = false;
        } else if pre_render && self.dot == 1 {
            self.status &= !0xE0; // Clear VBlank, Sprite 0 hit, Sprite overflow
            self.update_nmi();
        }

        // Advance dot/scanline (with odd-frame skip at 261,339)
        self.dot += 1;
        if pre_render && self.dot == 340 && rendering && (self.frame & 1) == 1 {
            self.dot = 0;
            self.scanline = 0;
            self.frame += 1;
            return true;
        }

        let mut frame_done = false;
        if self.dot >= 341 {
            self.dot = 0;
            self.scanline += 1;
            if self.scanline >= 262 {
                self.scanline = 0;
                self.frame += 1;
                frame_done = true;
            }
        }
        frame_done
    }

    fn apply_emphasis(&self, rgb: u32) -> u32 {
        let emph = (self.mask >> 5) & 0x07;
        if emph == 0 {
            return rgb;
        }
        let mut r = ((rgb >> 16) & 0xFF) as f32;
        let mut g = ((rgb >> 8) & 0xFF) as f32;
        let mut b = (rgb & 0xFF) as f32;
        if (emph & 1) == 0 {
            r *= 0.80;
        }
        if (emph & 2) == 0 {
            g *= 0.80;
        }
        if (emph & 4) == 0 {
            b *= 0.80;
        }
        ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
    }
}

