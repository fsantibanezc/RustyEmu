use serde::{Deserialize, Serialize};

pub trait SnesBus {
    fn read(&mut self, bank: u8, addr: u16) -> u8;
    fn write(&mut self, bank: u8, addr: u16, val: u8);
    fn idle(&mut self, master_cycles: u32);
    fn poll_nmi(&mut self) -> bool;
    fn poll_irq(&self) -> bool;
}

pub mod flags {
    pub const C: u8 = 0x01;
    pub const Z: u8 = 0x02;
    pub const I: u8 = 0x04;
    pub const D: u8 = 0x08;
    pub const X: u8 = 0x10;
    pub const M: u8 = 0x20;
    pub const V: u8 = 0x40;
    pub const N: u8 = 0x80;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu65816 {
    pub a: u16,
    pub x: u16,
    pub y: u16,
    pub sp: u16,
    pub d: u16,
    pub dbr: u8,
    pub pbr: u8,
    pub pc: u16,
    pub p: u8,
    pub e: bool,
    pub waiting: bool,
    pub stopped: bool,
}

impl Default for Cpu65816 {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu65816 {
    pub fn new() -> Self {
        Self {
            a: 0,
            x: 0,
            y: 0,
            sp: 0x01FF,
            d: 0,
            dbr: 0,
            pbr: 0,
            pc: 0,
            p: flags::M | flags::X | flags::I,
            e: true,
            waiting: false,
            stopped: false,
        }
    }

    pub fn reset(&mut self, bus: &mut impl SnesBus) {
        self.e = true;
        self.p = flags::M | flags::X | flags::I;
        self.sp = 0x01FF;
        self.d = 0;
        self.dbr = 0;
        self.pbr = 0;
        self.waiting = false;
        self.stopped = false;
        let lo = bus.read(0, 0xFFFC) as u16;
        let hi = bus.read(0, 0xFFFD) as u16;
        self.pc = (hi << 8) | lo;
    }

    #[inline]
    fn m8(&self) -> bool {
        self.e || (self.p & flags::M) != 0
    }

    #[inline]
    fn x8(&self) -> bool {
        self.e || (self.p & flags::X) != 0
    }

    #[inline]
    fn set_flag(&mut self, mask: u8, cond: bool) {
        if cond {
            self.p |= mask;
        } else {
            self.p &= !mask;
        }
    }

    fn normalize_regs(&mut self) {
        if self.e {
            self.p |= flags::M | flags::X;
            self.sp = 0x0100 | (self.sp & 0x00FF);
        }
        if self.x8() {
            self.x &= 0x00FF;
            self.y &= 0x00FF;
        }
    }

    #[inline]
    fn set_zn8(&mut self, val: u8) -> u8 {
        self.set_flag(flags::Z, val == 0);
        self.set_flag(flags::N, (val & 0x80) != 0);
        val
    }

    #[inline]
    fn set_zn16(&mut self, val: u16) -> u16 {
        self.set_flag(flags::Z, val == 0);
        self.set_flag(flags::N, (val & 0x8000) != 0);
        val
    }

    #[inline]
    fn fetch8(&mut self, bus: &mut impl SnesBus) -> u8 {
        let v = bus.read(self.pbr, self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    fn fetch16(&mut self, bus: &mut impl SnesBus) -> u16 {
        let lo = self.fetch8(bus) as u16;
        let hi = self.fetch8(bus) as u16;
        (hi << 8) | lo
    }

    #[inline]
    fn read16(&self, bus: &mut impl SnesBus, bank: u8, addr: u16) -> u16 {
        let lo = bus.read(bank, addr) as u16;
        let hi = bus.read(bank, addr.wrapping_add(1)) as u16;
        (hi << 8) | lo
    }

    #[inline]
    fn write16(&self, bus: &mut impl SnesBus, bank: u8, addr: u16, val: u16) {
        bus.write(bank, addr, val as u8);
        bus.write(bank, addr.wrapping_add(1), (val >> 8) as u8);
    }

    fn read_m(&self, bus: &mut impl SnesBus, bank: u8, addr: u16) -> u16 {
        if self.m8() {
            bus.read(bank, addr) as u16
        } else {
            self.read16(bus, bank, addr)
        }
    }

    fn write_m(&self, bus: &mut impl SnesBus, bank: u8, addr: u16, val: u16) {
        if self.m8() {
            bus.write(bank, addr, val as u8);
        } else {
            self.write16(bus, bank, addr, val);
        }
    }

    fn read_x(&self, bus: &mut impl SnesBus, bank: u8, addr: u16) -> u16 {
        if self.x8() {
            bus.read(bank, addr) as u16
        } else {
            self.read16(bus, bank, addr)
        }
    }

    #[inline]
    fn push8(&mut self, bus: &mut impl SnesBus, val: u8) {
        bus.write(0, self.sp, val);
        if self.e {
            self.sp = 0x0100 | ((self.sp as u8).wrapping_sub(1) as u16);
        } else {
            self.sp = self.sp.wrapping_sub(1);
        }
    }

    #[inline]
    fn pop8(&mut self, bus: &mut impl SnesBus) -> u8 {
        if self.e {
            self.sp = 0x0100 | ((self.sp as u8).wrapping_add(1) as u16);
        } else {
            self.sp = self.sp.wrapping_add(1);
        }
        bus.read(0, self.sp)
    }

    #[inline]
    fn push16(&mut self, bus: &mut impl SnesBus, val: u16) {
        self.push8(bus, (val >> 8) as u8);
        self.push8(bus, val as u8);
    }

    #[inline]
    fn pop16(&mut self, bus: &mut impl SnesBus) -> u16 {
        let lo = self.pop8(bus) as u16;
        let hi = self.pop8(bus) as u16;
        (hi << 8) | lo
    }

    fn interrupt(&mut self, bus: &mut impl SnesBus, native_vec: u16, emu_vec: u16, is_brk: bool) {
        self.waiting = false;
        if !self.e {
            self.push8(bus, self.pbr);
        }
        self.push16(bus, self.pc);
        let p_push = if self.e && !is_brk { self.p & !0x10 } else { self.p };
        self.push8(bus, p_push);
        self.p |= flags::I;
        self.p &= !flags::D;
        self.pbr = 0;
        let vec = if self.e { emu_vec } else { native_vec };
        self.pc = self.read16(bus, 0, vec);
    }

    #[inline]
    fn dp_wrap(&self, addr: u16) -> u16 {
        if self.e && (self.d & 0xFF) == 0 {
            (self.d & 0xFF00) | (addr & 0x00FF)
        } else {
            addr
        }
    }

    #[inline]
    fn read16_dp(&self, bus: &mut impl SnesBus, addr: u16) -> u16 {
        let lo = bus.read(0, addr) as u16;
        let hi = bus.read(0, self.dp_wrap(addr.wrapping_add(1))) as u16;
        (hi << 8) | lo
    }

    // Addressing modes returning (bank, addr)
    fn addr_dp(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let off = self.fetch8(bus) as u16;
        if (self.d & 0xFF) != 0 {
            bus.idle(6);
        }
        (0, self.d.wrapping_add(off))
    }

    fn addr_dp_x(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let off = self.fetch8(bus) as u16;
        bus.idle(6);
        (0, self.dp_wrap(self.d.wrapping_add(off).wrapping_add(self.x)))
    }

    fn addr_dp_y(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let off = self.fetch8(bus) as u16;
        bus.idle(6);
        (0, self.dp_wrap(self.d.wrapping_add(off).wrapping_add(self.y)))
    }

    fn addr_abs(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        (self.dbr, self.fetch16(bus))
    }

    fn addr_abs_x(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let base = ((self.dbr as u32) << 16) | (self.fetch16(bus) as u32);
        let eff = base.wrapping_add(self.x as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    fn addr_abs_y(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let base = ((self.dbr as u32) << 16) | (self.fetch16(bus) as u32);
        let eff = base.wrapping_add(self.y as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    fn addr_long(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let addr = self.fetch16(bus);
        let bank = self.fetch8(bus);
        (bank, addr)
    }

    fn addr_long_x(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let addr = self.fetch16(bus);
        let bank = self.fetch8(bus);
        let eff = (((bank as u32) << 16) | (addr as u32)).wrapping_add(self.x as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    fn addr_dp_ind(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, dp) = self.addr_dp(bus);
        (self.dbr, self.read16_dp(bus, dp))
    }

    fn addr_dp_ind_long(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, dp) = self.addr_dp(bus);
        let addr = self.read16(bus, 0, dp);
        let bank = bus.read(0, dp.wrapping_add(2));
        (bank, addr)
    }

    fn addr_dp_x_ind(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, dp) = self.addr_dp_x(bus);
        (self.dbr, self.read16_dp(bus, dp))
    }

    fn addr_dp_ind_y(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, dp) = self.addr_dp(bus);
        let base = ((self.dbr as u32) << 16) | (self.read16_dp(bus, dp) as u32);
        let eff = base.wrapping_add(self.y as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    fn addr_dp_ind_long_y(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, dp) = self.addr_dp(bus);
        let addr = self.read16(bus, 0, dp);
        let bank = bus.read(0, dp.wrapping_add(2));
        let eff = (((bank as u32) << 16) | (addr as u32)).wrapping_add(self.y as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    fn addr_sr(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let off = self.fetch8(bus) as u16;
        bus.idle(6);
        (0, self.sp.wrapping_add(off))
    }

    fn addr_sr_ind_y(&mut self, bus: &mut impl SnesBus) -> (u8, u16) {
        let (_, sr) = self.addr_sr(bus);
        let base = ((self.dbr as u32) << 16) | (self.read16(bus, 0, sr) as u32);
        bus.idle(6);
        let eff = base.wrapping_add(self.y as u32);
        ((eff >> 16) as u8, eff as u16)
    }

    // ALU operations
    fn adc(&mut self, val: u16) {
        let c = (self.p & flags::C) as u32;
        if self.m8() {
            let a = (self.a & 0xFF) as u32;
            let b = (val & 0xFF) as u32;
            let res = if (self.p & flags::D) != 0 {
                let mut lo = (a & 0x0F) + (b & 0x0F) + c;
                if lo > 0x09 { lo += 0x06; }
                let mut hi = (a >> 4) + (b >> 4) + (lo > 0x0F) as u32;
                self.set_flag(flags::V, (!(a ^ b) & (a ^ (hi << 4)) & 0x80) != 0);
                if hi > 0x09 { hi += 0x06; }
                self.set_flag(flags::C, hi > 0x0F);
                ((hi & 0x0F) << 4) | (lo & 0x0F)
            } else {
                let sum = a + b + c;
                self.set_flag(flags::C, sum > 0xFF);
                self.set_flag(flags::V, (!(a ^ b) & (a ^ sum) & 0x80) != 0);
                sum & 0xFF
            };
            self.a = (self.a & 0xFF00) | (self.set_zn8(res as u8) as u16);
        } else {
            let a = self.a as u32;
            let b = val as u32;
            let res = if (self.p & flags::D) != 0 {
                let mut r = 0u32;
                let mut carry = c;
                let mut v_flag = false;
                for nib in 0..4 {
                    let sh = nib * 4;
                    let mut d = ((a >> sh) & 0xF) + ((b >> sh) & 0xF) + carry;
                    if nib == 3 {
                        v_flag = (!(a ^ b) & (a ^ ((d & 0xF) << 12)) & 0x8000) != 0;
                    }
                    if d > 9 {
                        d += 6;
                        carry = 1;
                    } else {
                        carry = 0;
                    }
                    r |= (d & 0xF) << sh;
                }
                self.set_flag(flags::C, carry != 0);
                self.set_flag(flags::V, v_flag);
                r
            } else {
                let sum = a + b + c;
                self.set_flag(flags::C, sum > 0xFFFF);
                self.set_flag(flags::V, (!(a ^ b) & (a ^ sum) & 0x8000) != 0);
                sum & 0xFFFF
            };
            self.a = self.set_zn16(res as u16);
        }
    }

    fn sbc(&mut self, val: u16) {
        if (self.p & flags::D) == 0 {
            self.adc(val ^ 0xFFFF);
            return;
        }
        let borrow = if (self.p & flags::C) == 0 { 1u32 } else { 0u32 };
        if self.m8() {
            let a = (self.a & 0xFF) as i32;
            let b = (val & 0xFF) as i32;
            let mut lo = (a & 0x0F) - (b & 0x0F) - borrow as i32;
            if lo < 0 { lo = ((lo - 6) & 0x0F) - 0x10; }
            let mut res = (a & 0xF0) - (b & 0xF0) + lo;
            self.set_flag(flags::V, (((a ^ b) & (a ^ res)) & 0x80) != 0);
            if res < 0 { res -= 0x60; }
            self.set_flag(flags::C, res >= 0);
            self.a = (self.a & 0xFF00) | (self.set_zn8((res & 0xFF) as u8) as u16);
        } else {
            let a = self.a as u32;
            let b = val as u32;
            let mut r = 0u32;
            let mut brw = borrow as i32;
            let mut v_flag = false;
            for nib in 0..4 {
                let sh = nib * 4;
                let mut d = ((a >> sh) & 0xF) as i32 - ((b >> sh) & 0xF) as i32 - brw;
                if nib == 3 {
                    v_flag = (((a ^ b) & (a ^ (((d as u32) & 0xF) << 12))) & 0x8000) != 0;
                }
                if d < 0 {
                    d += 10;
                    brw = 1;
                } else {
                    brw = 0;
                }
                r |= ((d as u32) & 0xF) << sh;
            }
            self.set_flag(flags::C, brw == 0);
            self.set_flag(flags::V, v_flag);
            self.a = self.set_zn16(r as u16);
        }
    }

    fn cmp_m(&mut self, reg: u16, val: u16) {
        if self.m8() {
            let r = reg as u8;
            let v = val as u8;
            self.set_flag(flags::C, r >= v);
            self.set_zn8(r.wrapping_sub(v));
        } else {
            self.set_flag(flags::C, reg >= val);
            self.set_zn16(reg.wrapping_sub(val));
        }
    }

    fn cmp_x(&mut self, reg: u16, val: u16) {
        if self.x8() {
            let r = reg as u8;
            let v = val as u8;
            self.set_flag(flags::C, r >= v);
            self.set_zn8(r.wrapping_sub(v));
        } else {
            self.set_flag(flags::C, reg >= val);
            self.set_zn16(reg.wrapping_sub(val));
        }
    }

    fn branch(&mut self, bus: &mut impl SnesBus, cond: bool) {
        let off = self.fetch8(bus) as i8 as i16;
        if cond {
            bus.idle(6);
            self.pc = self.pc.wrapping_add_signed(off);
        }
    }

    fn load_a(&mut self, val: u16) {
        if self.m8() {
            self.a = (self.a & 0xFF00) | (self.set_zn8(val as u8) as u16);
        } else {
            self.a = self.set_zn16(val);
        }
    }

    fn load_x(&mut self, val: u16) {
        if self.x8() {
            self.x = self.set_zn8(val as u8) as u16;
        } else {
            self.x = self.set_zn16(val);
        }
    }

    fn load_y(&mut self, val: u16) {
        if self.x8() {
            self.y = self.set_zn8(val as u8) as u16;
        } else {
            self.y = self.set_zn16(val);
        }
    }

    fn alu_ora(&mut self, val: u16) {
        if self.m8() {
            let r = self.set_zn8((self.a as u8) | (val as u8));
            self.a = (self.a & 0xFF00) | (r as u16);
        } else {
            self.a = self.set_zn16(self.a | val);
        }
    }

    fn alu_and(&mut self, val: u16) {
        if self.m8() {
            let r = self.set_zn8((self.a as u8) & (val as u8));
            self.a = (self.a & 0xFF00) | (r as u16);
        } else {
            self.a = self.set_zn16(self.a & val);
        }
    }

    fn alu_eor(&mut self, val: u16) {
        if self.m8() {
            let r = self.set_zn8((self.a as u8) ^ (val as u8));
            self.a = (self.a & 0xFF00) | (r as u16);
        } else {
            self.a = self.set_zn16(self.a ^ val);
        }
    }

    fn rmw_op(&mut self, bus: &mut impl SnesBus, bank: u8, addr: u16, f: impl FnOnce(&mut Self, u16) -> u16) {
        let v = self.read_m(bus, bank, addr);
        bus.idle(6);
        let r = f(self, v);
        self.write_m(bus, bank, addr, r);
    }

    fn asl_v(&mut self, v: u16) -> u16 {
        if self.m8() {
            let b = v as u8;
            self.set_flag(flags::C, (b & 0x80) != 0);
            self.set_zn8(b << 1) as u16
        } else {
            self.set_flag(flags::C, (v & 0x8000) != 0);
            self.set_zn16(v << 1)
        }
    }

    fn lsr_v(&mut self, v: u16) -> u16 {
        if self.m8() {
            let b = v as u8;
            self.set_flag(flags::C, (b & 0x01) != 0);
            self.set_zn8(b >> 1) as u16
        } else {
            self.set_flag(flags::C, (v & 0x0001) != 0);
            self.set_zn16(v >> 1)
        }
    }

    fn rol_v(&mut self, v: u16) -> u16 {
        let c = (self.p & flags::C) as u16;
        if self.m8() {
            let b = v as u8;
            self.set_flag(flags::C, (b & 0x80) != 0);
            self.set_zn8((b << 1) | (c as u8)) as u16
        } else {
            self.set_flag(flags::C, (v & 0x8000) != 0);
            self.set_zn16((v << 1) | c)
        }
    }

    fn ror_v(&mut self, v: u16) -> u16 {
        let c = (self.p & flags::C) as u16;
        if self.m8() {
            let b = v as u8;
            self.set_flag(flags::C, (b & 0x01) != 0);
            self.set_zn8((b >> 1) | ((c as u8) << 7)) as u16
        } else {
            self.set_flag(flags::C, (v & 0x0001) != 0);
            self.set_zn16((v >> 1) | (c << 15))
        }
    }

    fn inc_v(&mut self, v: u16) -> u16 {
        if self.m8() {
            self.set_zn8((v as u8).wrapping_add(1)) as u16
        } else {
            self.set_zn16(v.wrapping_add(1))
        }
    }

    fn dec_v(&mut self, v: u16) -> u16 {
        if self.m8() {
            self.set_zn8((v as u8).wrapping_sub(1)) as u16
        } else {
            self.set_zn16(v.wrapping_sub(1))
        }
    }

    fn resolve_read_m(&mut self, bus: &mut impl SnesBus, op: u8) -> u16 {
        match op & 0x1F {
            0x09 => {
                if self.m8() {
                    self.fetch8(bus) as u16
                } else {
                    self.fetch16(bus)
                }
            }
            0x05 => { let (b, a) = self.addr_dp(bus); self.read_m(bus, b, a) }
            0x15 => { let (b, a) = self.addr_dp_x(bus); self.read_m(bus, b, a) }
            0x0D => { let (b, a) = self.addr_abs(bus); self.read_m(bus, b, a) }
            0x1D => { let (b, a) = self.addr_abs_x(bus); self.read_m(bus, b, a) }
            0x19 => { let (b, a) = self.addr_abs_y(bus); self.read_m(bus, b, a) }
            0x0F => { let (b, a) = self.addr_long(bus); self.read_m(bus, b, a) }
            0x1F => { let (b, a) = self.addr_long_x(bus); self.read_m(bus, b, a) }
            0x12 => { let (b, a) = self.addr_dp_ind(bus); self.read_m(bus, b, a) }
            0x07 => { let (b, a) = self.addr_dp_ind_long(bus); self.read_m(bus, b, a) }
            0x01 => { let (b, a) = self.addr_dp_x_ind(bus); self.read_m(bus, b, a) }
            0x11 => { let (b, a) = self.addr_dp_ind_y(bus); self.read_m(bus, b, a) }
            0x17 => { let (b, a) = self.addr_dp_ind_long_y(bus); self.read_m(bus, b, a) }
            0x03 => { let (b, a) = self.addr_sr(bus); self.read_m(bus, b, a) }
            0x13 => { let (b, a) = self.addr_sr_ind_y(bus); self.read_m(bus, b, a) }
            _ => 0,
        }
    }

    pub fn step(&mut self, bus: &mut impl SnesBus) {
        if self.stopped {
            bus.idle(6);
            return;
        }
        if bus.poll_nmi() {
            self.interrupt(bus, 0xFFEA, 0xFFFA, false);
            return;
        }
        if bus.poll_irq() {
            self.waiting = false;
            if (self.p & flags::I) == 0 {
                self.interrupt(bus, 0xFFEE, 0xFFFE, false);
                return;
            }
        }
        if self.waiting {
            bus.idle(6);
            return;
        }

        let op = self.fetch8(bus);
        match op {
            // Group 1 ALU (ORA, AND, EOR, ADC, LDA, CMP, SBC)
            0x01 | 0x03 | 0x05 | 0x07 | 0x09 | 0x0D | 0x0F | 0x11 | 0x12 | 0x13 | 0x15 | 0x17 | 0x19 | 0x1D | 0x1F => {
                let v = self.resolve_read_m(bus, op);
                self.alu_ora(v);
            }
            0x21 | 0x23 | 0x25 | 0x27 | 0x29 | 0x2D | 0x2F | 0x31 | 0x32 | 0x33 | 0x35 | 0x37 | 0x39 | 0x3D | 0x3F => {
                let v = self.resolve_read_m(bus, op);
                self.alu_and(v);
            }
            0x41 | 0x43 | 0x45 | 0x47 | 0x49 | 0x4D | 0x4F | 0x51 | 0x52 | 0x53 | 0x55 | 0x57 | 0x59 | 0x5D | 0x5F => {
                let v = self.resolve_read_m(bus, op);
                self.alu_eor(v);
            }
            0x61 | 0x63 | 0x65 | 0x67 | 0x69 | 0x6D | 0x6F | 0x71 | 0x72 | 0x73 | 0x75 | 0x77 | 0x79 | 0x7D | 0x7F => {
                let v = self.resolve_read_m(bus, op);
                self.adc(v);
            }
            0xA1 | 0xA3 | 0xA5 | 0xA7 | 0xA9 | 0xAD | 0xAF | 0xB1 | 0xB2 | 0xB3 | 0xB5 | 0xB7 | 0xB9 | 0xBD | 0xBF => {
                let v = self.resolve_read_m(bus, op);
                self.load_a(v);
            }
            0xC1 | 0xC3 | 0xC5 | 0xC7 | 0xC9 | 0xCD | 0xCF | 0xD1 | 0xD2 | 0xD3 | 0xD5 | 0xD7 | 0xD9 | 0xDD | 0xDF => {
                let v = self.resolve_read_m(bus, op);
                self.cmp_m(self.a, v);
            }
            0xE1 | 0xE3 | 0xE5 | 0xE7 | 0xE9 | 0xED | 0xEF | 0xF1 | 0xF2 | 0xF3 | 0xF5 | 0xF7 | 0xF9 | 0xFD | 0xFF => {
                let v = self.resolve_read_m(bus, op);
                self.sbc(v);
            }

            // STA
            0x85 => { let (b, a) = self.addr_dp(bus); self.write_m(bus, b, a, self.a); }
            0x95 => { let (b, a) = self.addr_dp_x(bus); self.write_m(bus, b, a, self.a); }
            0x8D => { let (b, a) = self.addr_abs(bus); self.write_m(bus, b, a, self.a); }
            0x9D => { let (b, a) = self.addr_abs_x(bus); self.write_m(bus, b, a, self.a); }
            0x99 => { let (b, a) = self.addr_abs_y(bus); self.write_m(bus, b, a, self.a); }
            0x8F => { let (b, a) = self.addr_long(bus); self.write_m(bus, b, a, self.a); }
            0x9F => { let (b, a) = self.addr_long_x(bus); self.write_m(bus, b, a, self.a); }
            0x92 => { let (b, a) = self.addr_dp_ind(bus); self.write_m(bus, b, a, self.a); }
            0x87 => { let (b, a) = self.addr_dp_ind_long(bus); self.write_m(bus, b, a, self.a); }
            0x81 => { let (b, a) = self.addr_dp_x_ind(bus); self.write_m(bus, b, a, self.a); }
            0x91 => { let (b, a) = self.addr_dp_ind_y(bus); self.write_m(bus, b, a, self.a); }
            0x97 => { let (b, a) = self.addr_dp_ind_long_y(bus); self.write_m(bus, b, a, self.a); }
            0x83 => { let (b, a) = self.addr_sr(bus); self.write_m(bus, b, a, self.a); }
            0x93 => { let (b, a) = self.addr_sr_ind_y(bus); self.write_m(bus, b, a, self.a); }

            // LDX / LDY
            0xA2 => { let v = if self.x8() { self.fetch8(bus) as u16 } else { self.fetch16(bus) }; self.load_x(v); }
            0xA6 => { let (b, a) = self.addr_dp(bus); let v = self.read_x(bus, b, a); self.load_x(v); }
            0xB6 => { let (b, a) = self.addr_dp_y(bus); let v = self.read_x(bus, b, a); self.load_x(v); }
            0xAE => { let (b, a) = self.addr_abs(bus); let v = self.read_x(bus, b, a); self.load_x(v); }
            0xBE => { let (b, a) = self.addr_abs_y(bus); let v = self.read_x(bus, b, a); self.load_x(v); }

            0xA0 => { let v = if self.x8() { self.fetch8(bus) as u16 } else { self.fetch16(bus) }; self.load_y(v); }
            0xA4 => { let (b, a) = self.addr_dp(bus); let v = self.read_x(bus, b, a); self.load_y(v); }
            0xB4 => { let (b, a) = self.addr_dp_x(bus); let v = self.read_x(bus, b, a); self.load_y(v); }
            0xAC => { let (b, a) = self.addr_abs(bus); let v = self.read_x(bus, b, a); self.load_y(v); }
            0xBC => { let (b, a) = self.addr_abs_x(bus); let v = self.read_x(bus, b, a); self.load_y(v); }

            // STX / STY / STZ
            0x86 => { let (b, a) = self.addr_dp(bus); if self.x8() { bus.write(b, a, self.x as u8); } else { self.write16(bus, b, a, self.x); } }
            0x96 => { let (b, a) = self.addr_dp_y(bus); if self.x8() { bus.write(b, a, self.x as u8); } else { self.write16(bus, b, a, self.x); } }
            0x8E => { let (b, a) = self.addr_abs(bus); if self.x8() { bus.write(b, a, self.x as u8); } else { self.write16(bus, b, a, self.x); } }
            0x84 => { let (b, a) = self.addr_dp(bus); if self.x8() { bus.write(b, a, self.y as u8); } else { self.write16(bus, b, a, self.y); } }
            0x94 => { let (b, a) = self.addr_dp_x(bus); if self.x8() { bus.write(b, a, self.y as u8); } else { self.write16(bus, b, a, self.y); } }
            0x8C => { let (b, a) = self.addr_abs(bus); if self.x8() { bus.write(b, a, self.y as u8); } else { self.write16(bus, b, a, self.y); } }
            0x64 => { let (b, a) = self.addr_dp(bus); self.write_m(bus, b, a, 0); }
            0x74 => { let (b, a) = self.addr_dp_x(bus); self.write_m(bus, b, a, 0); }
            0x9C => { let (b, a) = self.addr_abs(bus); self.write_m(bus, b, a, 0); }
            0x9E => { let (b, a) = self.addr_abs_x(bus); self.write_m(bus, b, a, 0); }

            // CPX / CPY / BIT / TSB / TRB
            0xE0 => { let v = if self.x8() { self.fetch8(bus) as u16 } else { self.fetch16(bus) }; self.cmp_x(self.x, v); }
            0xE4 => { let (b, a) = self.addr_dp(bus); let v = self.read_x(bus, b, a); self.cmp_x(self.x, v); }
            0xEC => { let (b, a) = self.addr_abs(bus); let v = self.read_x(bus, b, a); self.cmp_x(self.x, v); }
            0xC0 => { let v = if self.x8() { self.fetch8(bus) as u16 } else { self.fetch16(bus) }; self.cmp_x(self.y, v); }
            0xC4 => { let (b, a) = self.addr_dp(bus); let v = self.read_x(bus, b, a); self.cmp_x(self.y, v); }
            0xCC => { let (b, a) = self.addr_abs(bus); let v = self.read_x(bus, b, a); self.cmp_x(self.y, v); }

            0x89 => {
                let v = if self.m8() { self.fetch8(bus) as u16 } else { self.fetch16(bus) };
                if self.m8() { self.set_flag(flags::Z, ((self.a as u8) & (v as u8)) == 0); }
                else { self.set_flag(flags::Z, (self.a & v) == 0); }
            }
            0x24 | 0x34 | 0x2C | 0x3C => {
                let (b, a) = match op {
                    0x24 => self.addr_dp(bus),
                    0x34 => self.addr_dp_x(bus),
                    0x2C => self.addr_abs(bus),
                    _ => self.addr_abs_x(bus),
                };
                let v = self.read_m(bus, b, a);
                if self.m8() {
                    let vb = v as u8;
                    self.set_flag(flags::Z, ((self.a as u8) & vb) == 0);
                    self.p = (self.p & !(flags::N | flags::V)) | (vb & (flags::N | flags::V));
                } else {
                    self.set_flag(flags::Z, (self.a & v) == 0);
                    self.set_flag(flags::N, (v & 0x8000) != 0);
                    self.set_flag(flags::V, (v & 0x4000) != 0);
                }
            }
            0x04 | 0x0C => {
                let (b, a) = if op == 0x04 { self.addr_dp(bus) } else { self.addr_abs(bus) };
                let av = self.a;
                self.rmw_op(bus, b, a, |c, v| {
                    if c.m8() { c.set_flag(flags::Z, ((av as u8) & (v as u8)) == 0); v | (av & 0xFF) }
                    else { c.set_flag(flags::Z, (av & v) == 0); v | av }
                });
            }
            0x14 | 0x1C => {
                let (b, a) = if op == 0x14 { self.addr_dp(bus) } else { self.addr_abs(bus) };
                let av = self.a;
                self.rmw_op(bus, b, a, |c, v| {
                    if c.m8() { c.set_flag(flags::Z, ((av as u8) & (v as u8)) == 0); v & !(av & 0xFF) }
                    else { c.set_flag(flags::Z, (av & v) == 0); v & !av }
                });
            }

            // Shifts / Rotates / INC / DEC
            0x0A => { bus.idle(6); let r = self.asl_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0x06 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::asl_v); }
            0x16 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::asl_v); }
            0x0E => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::asl_v); }
            0x1E => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::asl_v); }

            0x4A => { bus.idle(6); let r = self.lsr_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0x46 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::lsr_v); }
            0x56 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::lsr_v); }
            0x4E => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::lsr_v); }
            0x5E => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::lsr_v); }

            0x2A => { bus.idle(6); let r = self.rol_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0x26 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::rol_v); }
            0x36 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::rol_v); }
            0x2E => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::rol_v); }
            0x3E => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::rol_v); }

            0x6A => { bus.idle(6); let r = self.ror_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0x66 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::ror_v); }
            0x76 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::ror_v); }
            0x6E => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::ror_v); }
            0x7E => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::ror_v); }

            0x1A => { bus.idle(6); let r = self.inc_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0xE6 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::inc_v); }
            0xF6 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::inc_v); }
            0xEE => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::inc_v); }
            0xFE => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::inc_v); }

            0x3A => { bus.idle(6); let r = self.dec_v(self.a); if self.m8() { self.a = (self.a & 0xFF00) | r; } else { self.a = r; } }
            0xC6 => { let (b, a) = self.addr_dp(bus); self.rmw_op(bus, b, a, Self::dec_v); }
            0xD6 => { let (b, a) = self.addr_dp_x(bus); self.rmw_op(bus, b, a, Self::dec_v); }
            0xCE => { let (b, a) = self.addr_abs(bus); self.rmw_op(bus, b, a, Self::dec_v); }
            0xDE => { let (b, a) = self.addr_abs_x(bus); self.rmw_op(bus, b, a, Self::dec_v); }

            0xE8 => { bus.idle(6); let v = self.x.wrapping_add(1); self.load_x(v); }
            0xCA => { bus.idle(6); let v = self.x.wrapping_sub(1); self.load_x(v); }
            0xC8 => { bus.idle(6); let v = self.y.wrapping_add(1); self.load_y(v); }
            0x88 => { bus.idle(6); let v = self.y.wrapping_sub(1); self.load_y(v); }

            // Branches
            0x10 => self.branch(bus, (self.p & flags::N) == 0),
            0x30 => self.branch(bus, (self.p & flags::N) != 0),
            0x50 => self.branch(bus, (self.p & flags::V) == 0),
            0x70 => self.branch(bus, (self.p & flags::V) != 0),
            0x90 => self.branch(bus, (self.p & flags::C) == 0),
            0xB0 => self.branch(bus, (self.p & flags::C) != 0),
            0xD0 => self.branch(bus, (self.p & flags::Z) == 0),
            0xF0 => self.branch(bus, (self.p & flags::Z) != 0),
            0x80 => self.branch(bus, true),
            0x82 => {
                let off = self.fetch16(bus) as i16;
                bus.idle(6);
                self.pc = self.pc.wrapping_add_signed(off);
            }

            // Jumps & Subroutines
            0x4C => self.pc = self.fetch16(bus),
            0x5C => { let a = self.fetch16(bus); self.pbr = self.fetch8(bus); self.pc = a; }
            0x6C => { let p = self.fetch16(bus); self.pc = self.read16(bus, 0, p); }
            0x7C => { let p = self.fetch16(bus).wrapping_add(self.x); self.pc = self.read16(bus, self.pbr, p); }
            0xDC => {
                let p = self.fetch16(bus);
                self.pc = self.read16(bus, 0, p);
                self.pbr = bus.read(0, p.wrapping_add(2));
            }
            0x20 => {
                let target = self.fetch16(bus);
                bus.idle(6);
                self.push16(bus, self.pc.wrapping_sub(1));
                self.pc = target;
            }
            0x22 => {
                let addr = self.fetch16(bus);
                let bank = self.fetch8(bus);
                bus.idle(6);
                self.push8(bus, self.pbr);
                self.push16(bus, self.pc.wrapping_sub(1));
                self.pbr = bank;
                self.pc = addr;
            }
            0xFC => {
                let p = self.fetch16(bus).wrapping_add(self.x);
                bus.idle(6);
                self.push16(bus, self.pc.wrapping_sub(1));
                self.pc = self.read16(bus, self.pbr, p);
            }
            0x60 => { bus.idle(12); self.pc = self.pop16(bus).wrapping_add(1); }
            0x6B => { bus.idle(12); self.pc = self.pop16(bus).wrapping_add(1); self.pbr = self.pop8(bus); }
            0x40 => {
                bus.idle(12);
                self.p = self.pop8(bus);
                self.pc = self.pop16(bus);
                if !self.e { self.pbr = self.pop8(bus); }
                self.normalize_regs();
            }

            // Stack & Transfers
            0x48 => { bus.idle(6); if self.m8() { self.push8(bus, self.a as u8); } else { self.push16(bus, self.a); } }
            0x68 => { bus.idle(12); let v = if self.m8() { self.pop8(bus) as u16 } else { self.pop16(bus) }; self.load_a(v); }
            0xDA => { bus.idle(6); if self.x8() { self.push8(bus, self.x as u8); } else { self.push16(bus, self.x); } }
            0xFA => { bus.idle(12); let v = if self.x8() { self.pop8(bus) as u16 } else { self.pop16(bus) }; self.load_x(v); }
            0x5A => { bus.idle(6); if self.x8() { self.push8(bus, self.y as u8); } else { self.push16(bus, self.y); } }
            0x7A => { bus.idle(12); let v = if self.x8() { self.pop8(bus) as u16 } else { self.pop16(bus) }; self.load_y(v); }
            0x08 => { bus.idle(6); self.push8(bus, self.p); }
            0x28 => { bus.idle(12); self.p = self.pop8(bus); self.normalize_regs(); }
            0x8B => { bus.idle(6); self.push8(bus, self.dbr); }
            0xAB => { bus.idle(12); let v = self.pop8(bus); self.dbr = self.set_zn8(v); }
            0x4B => { bus.idle(6); self.push8(bus, self.pbr); }
            0x0B => { bus.idle(6); self.push16(bus, self.d); }
            0x2B => { bus.idle(12); let v = self.pop16(bus); self.d = self.set_zn16(v); }
            0xF4 => { let v = self.fetch16(bus); self.push16(bus, v); }
            0xD4 => { let (_, dp) = self.addr_dp(bus); let v = self.read16(bus, 0, dp); self.push16(bus, v); }
            0x62 => { let off = self.fetch16(bus); bus.idle(6); self.push16(bus, self.pc.wrapping_add(off)); }

            0xAA => { bus.idle(6); let v = self.a; self.load_x(v); }
            0xA8 => { bus.idle(6); let v = self.a; self.load_y(v); }
            0x8A => { bus.idle(6); let v = self.x; self.load_a(v); }
            0x98 => { bus.idle(6); let v = self.y; self.load_a(v); }
            0xBA => { bus.idle(6); let v = self.sp; self.load_x(v); }
            0x9A => { bus.idle(6); self.sp = if self.e { 0x0100 | (self.x & 0xFF) } else { self.x }; }
            0x9B => { bus.idle(6); let v = self.x; self.load_y(v); }
            0xBB => { bus.idle(6); let v = self.y; self.load_x(v); }
            0x5B => { bus.idle(6); self.d = self.set_zn16(self.a); }
            0x7B => { bus.idle(6); self.a = self.set_zn16(self.d); }
            0x1B => { bus.idle(6); self.sp = if self.e { 0x0100 | (self.a & 0xFF) } else { self.a }; }
            0x3B => { bus.idle(6); self.a = self.set_zn16(self.sp); }
            0xEB => {
                bus.idle(12);
                let lo = (self.a >> 8) as u8;
                let hi = (self.a & 0xFF) as u16;
                self.a = (hi << 8) | (lo as u16);
                self.set_zn8(lo);
            }

            // Flags & Mode
            0x18 => { bus.idle(6); self.p &= !flags::C; }
            0x38 => { bus.idle(6); self.p |= flags::C; }
            0x58 => { bus.idle(6); self.p &= !flags::I; }
            0x78 => { bus.idle(6); self.p |= flags::I; }
            0xB8 => { bus.idle(6); self.p &= !flags::V; }
            0xD8 => { bus.idle(6); self.p &= !flags::D; }
            0xF8 => { bus.idle(6); self.p |= flags::D; }
            0xC2 => { let m = self.fetch8(bus); bus.idle(6); self.p &= !m; self.normalize_regs(); }
            0xE2 => { let m = self.fetch8(bus); bus.idle(6); self.p |= m; self.normalize_regs(); }
            0xFB => {
                bus.idle(6);
                let old_c = (self.p & flags::C) != 0;
                self.set_flag(flags::C, self.e);
                self.e = old_c;
                self.normalize_regs();
            }

            // Block Move MVN (0x54) / MVP (0x44)
            0x54 | 0x44 => {
                let dst_bank = self.fetch8(bus);
                let src_bank = self.fetch8(bus);
                self.dbr = dst_bank;
                let byte = bus.read(src_bank, self.x);
                bus.write(dst_bank, self.y, byte);
                bus.idle(12);
                if op == 0x54 {
                    self.x = self.x.wrapping_add(1);
                    self.y = self.y.wrapping_add(1);
                } else {
                    self.x = self.x.wrapping_sub(1);
                    self.y = self.y.wrapping_sub(1);
                }
                if self.x8() {
                    self.x &= 0xFF;
                    self.y &= 0xFF;
                }
                self.a = self.a.wrapping_sub(1);
                if self.a != 0xFFFF {
                    self.pc = self.pc.wrapping_sub(3);
                }
            }

            // Misc
            0x00 => { let _ = self.fetch8(bus); self.interrupt(bus, 0xFFE6, 0xFFFE, true); }
            0x02 => { let _ = self.fetch8(bus); self.interrupt(bus, 0xFFE4, 0xFFF4, false); }
            0x42 => { let _ = self.fetch8(bus); bus.idle(6); }
            0xCB => { bus.idle(6); self.waiting = true; }
            0xDB => { bus.idle(6); self.stopped = true; }
            0xEA => { bus.idle(6); }
            #[allow(unreachable_patterns)]
            _ => { bus.idle(6); }
        }
    }
}
