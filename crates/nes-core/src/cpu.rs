use serde::{Deserialize, Serialize};

pub trait CpuBus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
    fn poll_nmi(&mut self) -> bool;
    fn poll_irq(&self) -> bool;
}

pub mod flags {
    pub const C: u8 = 0x01;
    pub const Z: u8 = 0x02;
    pub const I: u8 = 0x04;
    pub const D: u8 = 0x08;
    pub const B: u8 = 0x10;
    pub const U: u8 = 0x20;
    pub const V: u8 = 0x40;
    pub const N: u8 = 0x80;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    pub p: u8,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            a: 0,
            x: 0,
            y: 0,
            sp: 0xFD,
            pc: 0,
            p: flags::I | flags::U,
        }
    }

    pub fn reset(&mut self, bus: &mut impl CpuBus) {
        self.a = 0;
        self.x = 0;
        self.y = 0;
        self.sp = 0xFD;
        self.p = flags::I | flags::U;
        let lo = bus.read(0xFFFC) as u16;
        let hi = bus.read(0xFFFD) as u16;
        self.pc = (hi << 8) | lo;
    }

    #[inline]
    fn set_zn(&mut self, val: u8) -> u8 {
        self.p = (self.p & !(flags::Z | flags::N))
            | (if val == 0 { flags::Z } else { 0 })
            | (val & flags::N);
        val
    }

    #[inline]
    fn set_flag(&mut self, mask: u8, cond: bool) {
        if cond {
            self.p |= mask;
        } else {
            self.p &= !mask;
        }
    }

    #[inline]
    fn fetch_pc(&mut self, bus: &mut impl CpuBus) -> u8 {
        let v = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    fn push(&mut self, bus: &mut impl CpuBus, val: u8) {
        bus.write(0x0100 | (self.sp as u16), val);
        self.sp = self.sp.wrapping_sub(1);
    }

    #[inline]
    fn pop(&mut self, bus: &mut impl CpuBus) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        bus.read(0x0100 | (self.sp as u16))
    }

    fn interrupt(&mut self, bus: &mut impl CpuBus, vector: u16) {
        let _ = bus.read(self.pc);
        let _ = bus.read(self.pc);
        self.push(bus, (self.pc >> 8) as u8);
        self.push(bus, self.pc as u8);
        self.push(bus, (self.p & !flags::B) | flags::U);
        self.p |= flags::I;
        let lo = bus.read(vector) as u16;
        let hi = bus.read(vector + 1) as u16;
        self.pc = (hi << 8) | lo;
    }

    // Addressing modes (each performs exact hardware cycle reads)
    fn addr_zp(&mut self, bus: &mut impl CpuBus) -> u16 {
        self.fetch_pc(bus) as u16
    }

    fn addr_zp_idx(&mut self, bus: &mut impl CpuBus, idx: u8) -> u16 {
        let zp = self.fetch_pc(bus);
        let _ = bus.read(zp as u16); // dummy read
        zp.wrapping_add(idx) as u16
    }

    fn addr_abs(&mut self, bus: &mut impl CpuBus) -> u16 {
        let lo = self.fetch_pc(bus) as u16;
        let hi = self.fetch_pc(bus) as u16;
        (hi << 8) | lo
    }

    fn addr_abs_idx_read(&mut self, bus: &mut impl CpuBus, idx: u8) -> u16 {
        let lo = self.fetch_pc(bus) as u16;
        let hi = self.fetch_pc(bus) as u16;
        let base = (hi << 8) | lo;
        let addr = base.wrapping_add(idx as u16);
        if (base & 0xFF00) != (addr & 0xFF00) {
            let _ = bus.read((base & 0xFF00) | (addr & 0x00FF));
        }
        addr
    }

    fn addr_abs_idx_write(&mut self, bus: &mut impl CpuBus, idx: u8) -> u16 {
        let lo = self.fetch_pc(bus) as u16;
        let hi = self.fetch_pc(bus) as u16;
        let base = (hi << 8) | lo;
        let addr = base.wrapping_add(idx as u16);
        let _ = bus.read((base & 0xFF00) | (addr & 0x00FF)); // always dummy read
        addr
    }

    fn addr_izx(&mut self, bus: &mut impl CpuBus) -> u16 {
        let ptr = self.fetch_pc(bus);
        let _ = bus.read(ptr as u16);
        let eff = ptr.wrapping_add(self.x);
        let lo = bus.read(eff as u16) as u16;
        let hi = bus.read(eff.wrapping_add(1) as u16) as u16;
        (hi << 8) | lo
    }

    fn addr_izy_read(&mut self, bus: &mut impl CpuBus) -> u16 {
        let ptr = self.fetch_pc(bus);
        let lo = bus.read(ptr as u16) as u16;
        let hi = bus.read(ptr.wrapping_add(1) as u16) as u16;
        let base = (hi << 8) | lo;
        let addr = base.wrapping_add(self.y as u16);
        if (base & 0xFF00) != (addr & 0xFF00) {
            let _ = bus.read((base & 0xFF00) | (addr & 0x00FF));
        }
        addr
    }

    fn addr_izy_write(&mut self, bus: &mut impl CpuBus) -> u16 {
        let ptr = self.fetch_pc(bus);
        let lo = bus.read(ptr as u16) as u16;
        let hi = bus.read(ptr.wrapping_add(1) as u16) as u16;
        let base = (hi << 8) | lo;
        let addr = base.wrapping_add(self.y as u16);
        let _ = bus.read((base & 0xFF00) | (addr & 0x00FF));
        addr
    }

    // ALU helpers
    fn adc(&mut self, val: u8) {
        let c = (self.p & flags::C) as u16;
        let sum = (self.a as u16) + (val as u16) + c;
        let res = sum as u8;
        self.set_flag(flags::C, sum > 0xFF);
        self.set_flag(flags::V, ((!(self.a ^ val)) & (self.a ^ res) & 0x80) != 0);
        self.a = self.set_zn(res);
    }

    fn sbc(&mut self, val: u8) {
        self.adc(val ^ 0xFF);
    }

    fn cmp(&mut self, reg: u8, val: u8) {
        let diff = reg.wrapping_sub(val);
        self.set_flag(flags::C, reg >= val);
        self.set_zn(diff);
    }

    fn branch(&mut self, bus: &mut impl CpuBus, cond: bool) {
        let offset = self.fetch_pc(bus) as i8 as i16;
        if cond {
            let _ = bus.read(self.pc);
            let target = self.pc.wrapping_add_signed(offset);
            if (self.pc & 0xFF00) != (target & 0xFF00) {
                let _ = bus.read((self.pc & 0xFF00) | (target & 0x00FF));
            }
            self.pc = target;
        }
    }

    fn rmw(&mut self, bus: &mut impl CpuBus, addr: u16, op: impl FnOnce(&mut Self, u8) -> u8) {
        let val = bus.read(addr);
        bus.write(addr, val); // 6502 RMW dummy write
        let res = op(self, val);
        bus.write(addr, res);
    }

    fn asl(&mut self, val: u8) -> u8 {
        self.set_flag(flags::C, (val & 0x80) != 0);
        self.set_zn(val << 1)
    }

    fn lsr(&mut self, val: u8) -> u8 {
        self.set_flag(flags::C, (val & 0x01) != 0);
        self.set_zn(val >> 1)
    }

    fn rol(&mut self, val: u8) -> u8 {
        let c = self.p & flags::C;
        self.set_flag(flags::C, (val & 0x80) != 0);
        self.set_zn((val << 1) | c)
    }

    fn ror(&mut self, val: u8) -> u8 {
        let c = (self.p & flags::C) << 7;
        self.set_flag(flags::C, (val & 0x01) != 0);
        self.set_zn((val >> 1) | c)
    }

    /// Execute one full instruction (plus any pending NMI/IRQ before it).
    pub fn step(&mut self, bus: &mut impl CpuBus) {
        if bus.poll_nmi() {
            self.interrupt(bus, 0xFFFA);
            return;
        }
        if (self.p & flags::I) == 0 && bus.poll_irq() {
            self.interrupt(bus, 0xFFFE);
            return;
        }

        let op = self.fetch_pc(bus);
        match op {
            // BRK / RTI / RTS / JSR / JMP
            0x00 => {
                let _ = self.fetch_pc(bus);
                self.push(bus, (self.pc >> 8) as u8);
                self.push(bus, self.pc as u8);
                self.push(bus, self.p | flags::B | flags::U);
                self.p |= flags::I;
                let lo = bus.read(0xFFFE) as u16;
                let hi = bus.read(0xFFFF) as u16;
                self.pc = (hi << 8) | lo;
            }
            0x40 => {
                let _ = bus.read(self.pc);
                let _ = bus.read(0x0100 | (self.sp as u16));
                self.p = (self.pop(bus) & !flags::B) | flags::U;
                let lo = self.pop(bus) as u16;
                let hi = self.pop(bus) as u16;
                self.pc = (hi << 8) | lo;
            }
            0x60 => {
                let _ = bus.read(self.pc);
                let _ = bus.read(0x0100 | (self.sp as u16));
                let lo = self.pop(bus) as u16;
                let hi = self.pop(bus) as u16;
                let ret = (hi << 8) | lo;
                let _ = bus.read(ret);
                self.pc = ret.wrapping_add(1);
            }
            0x20 => {
                let lo = self.fetch_pc(bus) as u16;
                let _ = bus.read(0x0100 | (self.sp as u16));
                let ret = self.pc;
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                let hi = self.fetch_pc(bus) as u16;
                self.pc = (hi << 8) | lo;
            }
            0x4C => {
                self.pc = self.addr_abs(bus);
            }
            0x6C => {
                let ptr = self.addr_abs(bus);
                let lo = bus.read(ptr) as u16;
                // 6502 page-wrapping bug on indirect JMP
                let hi_addr = (ptr & 0xFF00) | ((ptr.wrapping_add(1)) & 0x00FF);
                let hi = bus.read(hi_addr) as u16;
                self.pc = (hi << 8) | lo;
            }

            // Branches
            0x10 => self.branch(bus, (self.p & flags::N) == 0),
            0x30 => self.branch(bus, (self.p & flags::N) != 0),
            0x50 => self.branch(bus, (self.p & flags::V) == 0),
            0x70 => self.branch(bus, (self.p & flags::V) != 0),
            0x90 => self.branch(bus, (self.p & flags::C) == 0),
            0xB0 => self.branch(bus, (self.p & flags::C) != 0),
            0xD0 => self.branch(bus, (self.p & flags::Z) == 0),
            0xF0 => self.branch(bus, (self.p & flags::Z) != 0),

            // Flags & Implied
            0x18 => { let _ = bus.read(self.pc); self.p &= !flags::C; }
            0x38 => { let _ = bus.read(self.pc); self.p |= flags::C; }
            0x58 => { let _ = bus.read(self.pc); self.p &= !flags::I; }
            0x78 => { let _ = bus.read(self.pc); self.p |= flags::I; }
            0xB8 => { let _ = bus.read(self.pc); self.p &= !flags::V; }
            0xD8 => { let _ = bus.read(self.pc); self.p &= !flags::D; }
            0xF8 => { let _ = bus.read(self.pc); self.p |= flags::D; }

            0xEA | 0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => { let _ = bus.read(self.pc); }
            0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 | 0x04 | 0x44 | 0x64 => {
                let _ = self.fetch_pc(bus);
            }
            0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => {
                let _ = self.addr_zp_idx(bus, self.x);
            }
            0x0C => {
                let a = self.addr_abs(bus);
                let _ = bus.read(a);
            }
            0x1C | 0x3C | 0x5C | 0x7C | 0xDC | 0xFC => {
                let a = self.addr_abs_idx_read(bus, self.x);
                let _ = bus.read(a);
            }

            // Stack & Register Transfers
            0x48 => { let _ = bus.read(self.pc); self.push(bus, self.a); }
            0x68 => {
                let _ = bus.read(self.pc);
                let _ = bus.read(0x0100 | (self.sp as u16));
                let v = self.pop(bus);
                self.a = self.set_zn(v);
            }
            0x08 => { let _ = bus.read(self.pc); self.push(bus, self.p | flags::B | flags::U); }
            0x28 => {
                let _ = bus.read(self.pc);
                let _ = bus.read(0x0100 | (self.sp as u16));
                self.p = (self.pop(bus) & !flags::B) | flags::U;
            }
            0xAA => { let _ = bus.read(self.pc); self.x = self.set_zn(self.a); }
            0xA8 => { let _ = bus.read(self.pc); self.y = self.set_zn(self.a); }
            0xBA => { let _ = bus.read(self.pc); self.x = self.set_zn(self.sp); }
            0x8A => { let _ = bus.read(self.pc); self.a = self.set_zn(self.x); }
            0x9A => { let _ = bus.read(self.pc); self.sp = self.x; }
            0x98 => { let _ = bus.read(self.pc); self.a = self.set_zn(self.y); }
            0xE8 => { let _ = bus.read(self.pc); self.x = self.set_zn(self.x.wrapping_add(1)); }
            0xC8 => { let _ = bus.read(self.pc); self.y = self.set_zn(self.y.wrapping_add(1)); }
            0xCA => { let _ = bus.read(self.pc); self.x = self.set_zn(self.x.wrapping_sub(1)); }
            0x88 => { let _ = bus.read(self.pc); self.y = self.set_zn(self.y.wrapping_sub(1)); }

            // LDA
            0xA9 => { let v = self.fetch_pc(bus); self.a = self.set_zn(v); }
            0xA5 => { let a = self.addr_zp(bus); let v = bus.read(a); self.a = self.set_zn(v); }
            0xB5 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.a = self.set_zn(v); }
            0xAD => { let a = self.addr_abs(bus); let v = bus.read(a); self.a = self.set_zn(v); }
            0xBD => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.a = self.set_zn(v); }
            0xB9 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.a = self.set_zn(v); }
            0xA1 => { let a = self.addr_izx(bus); let v = bus.read(a); self.a = self.set_zn(v); }
            0xB1 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.a = self.set_zn(v); }

            // LDX
            0xA2 => { let v = self.fetch_pc(bus); self.x = self.set_zn(v); }
            0xA6 => { let a = self.addr_zp(bus); let v = bus.read(a); self.x = self.set_zn(v); }
            0xB6 => { let a = self.addr_zp_idx(bus, self.y); let v = bus.read(a); self.x = self.set_zn(v); }
            0xAE => { let a = self.addr_abs(bus); let v = bus.read(a); self.x = self.set_zn(v); }
            0xBE => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.x = self.set_zn(v); }

            // LDY
            0xA0 => { let v = self.fetch_pc(bus); self.y = self.set_zn(v); }
            0xA4 => { let a = self.addr_zp(bus); let v = bus.read(a); self.y = self.set_zn(v); }
            0xB4 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.y = self.set_zn(v); }
            0xAC => { let a = self.addr_abs(bus); let v = bus.read(a); self.y = self.set_zn(v); }
            0xBC => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.y = self.set_zn(v); }

            // STA / STX / STY
            0x85 => { let a = self.addr_zp(bus); bus.write(a, self.a); }
            0x95 => { let a = self.addr_zp_idx(bus, self.x); bus.write(a, self.a); }
            0x8D => { let a = self.addr_abs(bus); bus.write(a, self.a); }
            0x9D => { let a = self.addr_abs_idx_write(bus, self.x); bus.write(a, self.a); }
            0x99 => { let a = self.addr_abs_idx_write(bus, self.y); bus.write(a, self.a); }
            0x81 => { let a = self.addr_izx(bus); bus.write(a, self.a); }
            0x91 => { let a = self.addr_izy_write(bus); bus.write(a, self.a); }

            0x86 => { let a = self.addr_zp(bus); bus.write(a, self.x); }
            0x96 => { let a = self.addr_zp_idx(bus, self.y); bus.write(a, self.x); }
            0x8E => { let a = self.addr_abs(bus); bus.write(a, self.x); }

            0x84 => { let a = self.addr_zp(bus); bus.write(a, self.y); }
            0x94 => { let a = self.addr_zp_idx(bus, self.x); bus.write(a, self.y); }
            0x8C => { let a = self.addr_abs(bus); bus.write(a, self.y); }

            // ORA
            0x09 => { let v = self.fetch_pc(bus); self.a = self.set_zn(self.a | v); }
            0x05 => { let a = self.addr_zp(bus); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x15 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x0D => { let a = self.addr_abs(bus); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x1D => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x19 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x01 => { let a = self.addr_izx(bus); let v = bus.read(a); self.a = self.set_zn(self.a | v); }
            0x11 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.a = self.set_zn(self.a | v); }

            // AND
            0x29 => { let v = self.fetch_pc(bus); self.a = self.set_zn(self.a & v); }
            0x25 => { let a = self.addr_zp(bus); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x35 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x2D => { let a = self.addr_abs(bus); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x3D => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x39 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x21 => { let a = self.addr_izx(bus); let v = bus.read(a); self.a = self.set_zn(self.a & v); }
            0x31 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.a = self.set_zn(self.a & v); }

            // EOR
            0x49 => { let v = self.fetch_pc(bus); self.a = self.set_zn(self.a ^ v); }
            0x45 => { let a = self.addr_zp(bus); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x55 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x4D => { let a = self.addr_abs(bus); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x5D => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x59 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x41 => { let a = self.addr_izx(bus); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }
            0x51 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.a = self.set_zn(self.a ^ v); }

            // ADC
            0x69 => { let v = self.fetch_pc(bus); self.adc(v); }
            0x65 => { let a = self.addr_zp(bus); let v = bus.read(a); self.adc(v); }
            0x75 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.adc(v); }
            0x6D => { let a = self.addr_abs(bus); let v = bus.read(a); self.adc(v); }
            0x7D => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.adc(v); }
            0x79 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.adc(v); }
            0x61 => { let a = self.addr_izx(bus); let v = bus.read(a); self.adc(v); }
            0x71 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.adc(v); }

            // SBC (including unofficial 0xEB)
            0xE9 | 0xEB => { let v = self.fetch_pc(bus); self.sbc(v); }
            0xE5 => { let a = self.addr_zp(bus); let v = bus.read(a); self.sbc(v); }
            0xF5 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.sbc(v); }
            0xED => { let a = self.addr_abs(bus); let v = bus.read(a); self.sbc(v); }
            0xFD => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.sbc(v); }
            0xF9 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.sbc(v); }
            0xE1 => { let a = self.addr_izx(bus); let v = bus.read(a); self.sbc(v); }
            0xF1 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.sbc(v); }

            // CMP / CPX / CPY
            0xC9 => { let v = self.fetch_pc(bus); self.cmp(self.a, v); }
            0xC5 => { let a = self.addr_zp(bus); let v = bus.read(a); self.cmp(self.a, v); }
            0xD5 => { let a = self.addr_zp_idx(bus, self.x); let v = bus.read(a); self.cmp(self.a, v); }
            0xCD => { let a = self.addr_abs(bus); let v = bus.read(a); self.cmp(self.a, v); }
            0xDD => { let a = self.addr_abs_idx_read(bus, self.x); let v = bus.read(a); self.cmp(self.a, v); }
            0xD9 => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.cmp(self.a, v); }
            0xC1 => { let a = self.addr_izx(bus); let v = bus.read(a); self.cmp(self.a, v); }
            0xD1 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.cmp(self.a, v); }

            0xE0 => { let v = self.fetch_pc(bus); self.cmp(self.x, v); }
            0xE4 => { let a = self.addr_zp(bus); let v = bus.read(a); self.cmp(self.x, v); }
            0xEC => { let a = self.addr_abs(bus); let v = bus.read(a); self.cmp(self.x, v); }

            0xC0 => { let v = self.fetch_pc(bus); self.cmp(self.y, v); }
            0xC4 => { let a = self.addr_zp(bus); let v = bus.read(a); self.cmp(self.y, v); }
            0xCC => { let a = self.addr_abs(bus); let v = bus.read(a); self.cmp(self.y, v); }

            // BIT
            0x24 | 0x2C => {
                let a = if op == 0x24 { self.addr_zp(bus) } else { self.addr_abs(bus) };
                let v = bus.read(a);
                self.set_flag(flags::Z, (self.a & v) == 0);
                self.p = (self.p & !(flags::V | flags::N)) | (v & (flags::V | flags::N));
            }

            // Shifts & Rotates
            0x0A => { let _ = bus.read(self.pc); self.a = self.asl(self.a); }
            0x06 => { let a = self.addr_zp(bus); self.rmw(bus, a, Self::asl); }
            0x16 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, Self::asl); }
            0x0E => { let a = self.addr_abs(bus); self.rmw(bus, a, Self::asl); }
            0x1E => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, Self::asl); }

            0x4A => { let _ = bus.read(self.pc); self.a = self.lsr(self.a); }
            0x46 => { let a = self.addr_zp(bus); self.rmw(bus, a, Self::lsr); }
            0x56 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, Self::lsr); }
            0x4E => { let a = self.addr_abs(bus); self.rmw(bus, a, Self::lsr); }
            0x5E => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, Self::lsr); }

            0x2A => { let _ = bus.read(self.pc); self.a = self.rol(self.a); }
            0x26 => { let a = self.addr_zp(bus); self.rmw(bus, a, Self::rol); }
            0x36 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, Self::rol); }
            0x2E => { let a = self.addr_abs(bus); self.rmw(bus, a, Self::rol); }
            0x3E => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, Self::rol); }

            0x6A => { let _ = bus.read(self.pc); self.a = self.ror(self.a); }
            0x66 => { let a = self.addr_zp(bus); self.rmw(bus, a, Self::ror); }
            0x76 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, Self::ror); }
            0x6E => { let a = self.addr_abs(bus); self.rmw(bus, a, Self::ror); }
            0x7E => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, Self::ror); }

            // INC / DEC
            0xE6 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_add(1))); }
            0xF6 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_add(1))); }
            0xEE => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_add(1))); }
            0xFE => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_add(1))); }

            0xC6 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_sub(1))); }
            0xD6 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_sub(1))); }
            0xCE => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_sub(1))); }
            0xDE => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| c.set_zn(v.wrapping_sub(1))); }

            // Common Unofficial Opcodes (LAX, SAX, DCP, ISC, SLO, RLA, SRE, RRA)
            0xA7 => { let a = self.addr_zp(bus); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }
            0xB7 => { let a = self.addr_zp_idx(bus, self.y); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }
            0xAF => { let a = self.addr_abs(bus); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }
            0xBF => { let a = self.addr_abs_idx_read(bus, self.y); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }
            0xA3 => { let a = self.addr_izx(bus); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }
            0xB3 => { let a = self.addr_izy_read(bus); let v = bus.read(a); self.a = self.set_zn(v); self.x = self.a; }

            0x87 => { let a = self.addr_zp(bus); bus.write(a, self.a & self.x); }
            0x97 => { let a = self.addr_zp_idx(bus, self.y); bus.write(a, self.a & self.x); }
            0x8F => { let a = self.addr_abs(bus); bus.write(a, self.a & self.x); }
            0x83 => { let a = self.addr_izx(bus); bus.write(a, self.a & self.x); }

            0xC7 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xD7 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xCF => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xDF => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xDB => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xC3 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }
            0xD3 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_sub(1); c.cmp(c.a, r); r }); }

            0xE7 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xF7 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xEF => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xFF => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xFB => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xE3 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }
            0xF3 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = v.wrapping_add(1); c.sbc(r); r }); }

            0x07 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x17 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x0F => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x1F => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x1B => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x03 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }
            0x13 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = c.asl(v); c.a = c.set_zn(c.a | r); r }); }

            0x27 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x37 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x2F => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x3F => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x3B => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x23 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }
            0x33 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = c.rol(v); c.a = c.set_zn(c.a & r); r }); }

            0x47 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x57 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x4F => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x5F => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x5B => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x43 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }
            0x53 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = c.lsr(v); c.a = c.set_zn(c.a ^ r); r }); }

            0x67 => { let a = self.addr_zp(bus); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x77 => { let a = self.addr_zp_idx(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x6F => { let a = self.addr_abs(bus); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x7F => { let a = self.addr_abs_idx_write(bus, self.x); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x7B => { let a = self.addr_abs_idx_write(bus, self.y); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x63 => { let a = self.addr_izx(bus); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }
            0x73 => { let a = self.addr_izy_write(bus); self.rmw(bus, a, |c, v| { let r = c.ror(v); c.adc(r); r }); }

            _ => {
                // Remaining unofficial/kil opcodes treated as 1-cycle NOP
                let _ = bus.read(self.pc);
            }
        }
    }
}

