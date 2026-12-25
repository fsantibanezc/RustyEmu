use serde::{Deserialize, Serialize};

const IPL_ROM: [u8; 64] = [
    0xCD, 0xEF, 0xBD, 0xE8, 0x00, 0xC6, 0x1D, 0xD0, 0xFC, 0x8F, 0xAA, 0xF4, 0x8F, 0xBB, 0xF5, 0x78,
    0xCC, 0xF4, 0xD0, 0xFB, 0x2F, 0x19, 0xEB, 0xF4, 0xD0, 0xFC, 0x7E, 0xF4, 0xD0, 0x0B, 0xE4, 0xF5,
    0xCB, 0xF4, 0xD7, 0x00, 0xFC, 0xD0, 0xF3, 0xAB, 0x01, 0x10, 0xEF, 0x7E, 0xF4, 0x10, 0xEB, 0xBA,
    0xF6, 0xDA, 0x00, 0xBA, 0xF4, 0xC4, 0xF4, 0xDD, 0x5D, 0xD0, 0xDB, 0x1F, 0x00, 0x00, 0xC0, 0xFF,
];

#[rustfmt::skip]
const GAUSS_TABLE: [i16; 512] = [
    0x000, 0x000, 0x000, 0x000, 0x000, 0x000, 0x000, 0x000,
    0x000, 0x000, 0x000, 0x000, 0x000, 0x000, 0x000, 0x000,
    0x000, 0x000, 0x001, 0x001, 0x001, 0x001, 0x002, 0x002,
    0x002, 0x003, 0x003, 0x003, 0x004, 0x004, 0x004, 0x005,
    0x005, 0x006, 0x006, 0x007, 0x007, 0x008, 0x008, 0x009,
    0x009, 0x00A, 0x00A, 0x00B, 0x00B, 0x00C, 0x00D, 0x00D,
    0x00E, 0x00F, 0x00F, 0x010, 0x011, 0x012, 0x013, 0x013,
    0x014, 0x015, 0x016, 0x017, 0x018, 0x019, 0x01A, 0x01B,
    0x01C, 0x01C, 0x01D, 0x01D, 0x01E, 0x01E, 0x01F, 0x01F,
    0x020, 0x021, 0x021, 0x022, 0x022, 0x023, 0x023, 0x024,
    0x025, 0x025, 0x026, 0x026, 0x027, 0x028, 0x028, 0x029,
    0x02A, 0x02A, 0x02B, 0x02C, 0x02C, 0x02D, 0x02E, 0x02F,
    0x02F, 0x030, 0x031, 0x032, 0x033, 0x033, 0x034, 0x035,
    0x036, 0x037, 0x038, 0x038, 0x039, 0x03A, 0x03B, 0x03C,
    0x03D, 0x03E, 0x03F, 0x040, 0x041, 0x042, 0x043, 0x044,
    0x045, 0x046, 0x047, 0x048, 0x049, 0x04A, 0x04B, 0x04C,
    0x04D, 0x04F, 0x050, 0x051, 0x052, 0x053, 0x055, 0x056,
    0x057, 0x058, 0x05A, 0x05B, 0x05C, 0x05E, 0x05F, 0x060,
    0x062, 0x063, 0x064, 0x066, 0x067, 0x069, 0x06A, 0x06C,
    0x06D, 0x06F, 0x070, 0x072, 0x073, 0x075, 0x076, 0x078,
    0x07A, 0x07B, 0x07D, 0x07F, 0x080, 0x082, 0x084, 0x086,
    0x087, 0x089, 0x08B, 0x08D, 0x08F, 0x091, 0x092, 0x094,
    0x096, 0x098, 0x09A, 0x09C, 0x09E, 0x0A0, 0x0A2, 0x0A4,
    0x0A6, 0x0A8, 0x0AB, 0x0AD, 0x0AF, 0x0B1, 0x0B3, 0x0B6,
    0x0B8, 0x0BA, 0x0BC, 0x0BF, 0x0C1, 0x0C3, 0x0C6, 0x0C8,
    0x0CA, 0x0CD, 0x0CF, 0x0D2, 0x0D4, 0x0D7, 0x0D9, 0x0DC,
    0x0DF, 0x0E1, 0x0E4, 0x0E6, 0x0E9, 0x0EC, 0x0EE, 0x0F1,
    0x0F4, 0x0F7, 0x0FA, 0x0FC, 0x0FF, 0x102, 0x105, 0x108,
    0x10B, 0x10E, 0x111, 0x114, 0x117, 0x11A, 0x11D, 0x120,
    0x123, 0x126, 0x129, 0x12D, 0x130, 0x133, 0x136, 0x139,
    0x13D, 0x140, 0x143, 0x147, 0x14A, 0x14E, 0x151, 0x154,
    0x158, 0x15B, 0x15F, 0x162, 0x166, 0x16A, 0x16D, 0x171,
    0x174, 0x178, 0x17C, 0x17F, 0x183, 0x187, 0x18B, 0x18E,
    0x192, 0x196, 0x19A, 0x19E, 0x1A2, 0x1A6, 0x1AA, 0x1AE,
    0x1B2, 0x1B6, 0x1BA, 0x1BE, 0x1C2, 0x1C6, 0x1CA, 0x1CE,
    0x1D2, 0x1D6, 0x1DA, 0x1DF, 0x1E3, 0x1E7, 0x1EB, 0x1EF,
    0x1F4, 0x1F8, 0x1FC, 0x201, 0x205, 0x209, 0x20E, 0x212,
    0x217, 0x21B, 0x21F, 0x224, 0x228, 0x22D, 0x231, 0x236,
    0x23A, 0x23F, 0x243, 0x248, 0x24D, 0x251, 0x256, 0x25A,
    0x25F, 0x264, 0x268, 0x26D, 0x272, 0x277, 0x27B, 0x280,
    0x285, 0x289, 0x28E, 0x293, 0x298, 0x29C, 0x2A1, 0x2A6,
    0x2AB, 0x2B0, 0x2B4, 0x2B9, 0x2BE, 0x2C3, 0x2C8, 0x2CD,
    0x2D1, 0x2D6, 0x2DB, 0x2E0, 0x2E5, 0x2EA, 0x2EF, 0x2F4,
    0x2F8, 0x2FD, 0x302, 0x307, 0x30C, 0x311, 0x316, 0x31B,
    0x320, 0x324, 0x329, 0x32E, 0x333, 0x338, 0x33D, 0x342,
    0x347, 0x34B, 0x350, 0x355, 0x35A, 0x35F, 0x364, 0x369,
    0x36D, 0x372, 0x377, 0x37C, 0x381, 0x385, 0x38A, 0x38F,
    0x394, 0x398, 0x39D, 0x3A2, 0x3A7, 0x3AB, 0x3B0, 0x3B5,
    0x3B9, 0x3BE, 0x3C3, 0x3C7, 0x3CC, 0x3D0, 0x3D5, 0x3DA,
    0x3DE, 0x3E3, 0x3E7, 0x3EC, 0x3F0, 0x3F5, 0x3F9, 0x3FD,
    0x402, 0x406, 0x40B, 0x40F, 0x413, 0x417, 0x41C, 0x420,
    0x424, 0x428, 0x42C, 0x431, 0x435, 0x439, 0x43D, 0x441,
    0x445, 0x449, 0x44D, 0x451, 0x455, 0x459, 0x45C, 0x460,
    0x464, 0x468, 0x46B, 0x46F, 0x473, 0x476, 0x47A, 0x47D,
    0x481, 0x484, 0x488, 0x48B, 0x48F, 0x492, 0x495, 0x499,
    0x49C, 0x49F, 0x4A2, 0x4A5, 0x4A9, 0x4AC, 0x4AF, 0x4B2,
    0x4B4, 0x4B7, 0x4BA, 0x4BD, 0x4C0, 0x4C3, 0x4C5, 0x4C8,
    0x4CB, 0x4CD, 0x4D0, 0x4D2, 0x4D5, 0x4D7, 0x4D9, 0x4DC,
    0x4DE, 0x4E0, 0x4E2, 0x4E5, 0x4E7, 0x4E9, 0x4EB, 0x4ED,
    0x4EF, 0x4F0, 0x4F2, 0x4F4, 0x4F6, 0x4F7, 0x4F9, 0x4FB,
    0x4FC, 0x4FE, 0x4FF, 0x501, 0x502, 0x503, 0x504, 0x506,
    0x507, 0x508, 0x509, 0x50A, 0x50B, 0x50C, 0x50D, 0x50E,
    0x50E, 0x50F, 0x510, 0x510, 0x511, 0x512, 0x512, 0x512,
    0x513, 0x513, 0x513, 0x514, 0x514, 0x514, 0x514, 0x514,
];

#[derive(Clone, Default, Serialize, Deserialize)]
struct Voice {
    brr_addr: u16,
    brr_offset: u16,
    pitch_pos: u16,
    buf: [i16; 20],
    env: i32,
    env_mode: u8, // 0=attack, 1=decay, 2=sustain, 3=release
    env_counter: u16,
    key_on: bool,
    end_flag: bool,
    loop_flag: bool,
    stop_next_block: bool,
    kon_delay: u8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Spc700 {
    pub ram: Vec<u8>,
    pub dsp_regs: Vec<u8>,
    pub cpu_to_spc: [u8; 4],
    pub spc_to_cpu: [u8; 4],

    // SPC700 CPU registers
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    pub psw: u8, // N V P B H I Z C

    // Control & Timers
    control: u8,
    dsp_addr: u8,
    timer_targets: [u8; 3],
    timer_prescale: [u8; 2],
    timer_divs: [u8; 3],
    timer_counters: [u8; 3],
    cycle_accum: i64,
    timer_tick_accum: u32,
    dsp_div: bool,

    // DSP
    voices: [Voice; 8],
    global_env_counter: u16,
    noise_lfsr: i16,
    echo_pos: u16,
    echo_esa: u8,
    echo_edl: u8,
    echo_hist_l: [i32; 8],
    echo_hist_r: [i32; 8],
    echo_hist_idx: usize,
    pending_kon: u8,
    dsp_poll_toggle: bool,
    hist_l: [i16; 4],
    hist_r: [i16; 4],
    resample_accum: f64,
    #[serde(skip)]
    samples: Vec<i16>,
}

impl Default for Spc700 {
    fn default() -> Self {
        Self::new()
    }
}

impl Spc700 {
    pub fn new() -> Self {
        let mut s = Self {
            ram: vec![0xFF; 65536],
            dsp_regs: vec![0; 128],
            cpu_to_spc: [0; 4],
            spc_to_cpu: [0; 4],
            a: 0,
            x: 0,
            y: 0,
            sp: 0xEF,
            pc: 0xFFC0,
            psw: 0x02,
            control: 0x80,
            dsp_addr: 0,
            timer_targets: [0; 3],
            timer_prescale: [0; 2],
            timer_divs: [0; 3],
            timer_counters: [0; 3],
            cycle_accum: 0,
            timer_tick_accum: 0,
            dsp_div: false,
            voices: Default::default(),
            global_env_counter: 0,
            noise_lfsr: 0x4000,
            echo_pos: 0,
            echo_esa: 0,
            echo_edl: 0,
            echo_hist_l: [0; 8],
            echo_hist_r: [0; 8],
            echo_hist_idx: 0,
            pending_kon: 0,
            dsp_poll_toggle: false,
            hist_l: [0; 4],
            hist_r: [0; 4],
            resample_accum: 0.0,
            samples: Vec::with_capacity(2048),
        };
        s.reset();
        s
    }

    pub fn reset(&mut self) {
        self.control = 0x80;
        self.dsp_regs[0x6C] = 0xE0; // Soft reset + Mute + Echo write disabled
        self.pc = u16::from_le_bytes([IPL_ROM[62], IPL_ROM[63]]);
        self.sp = 0xEF;
        self.a = 0;
        self.x = 0;
        self.y = 0;
        self.psw = 0x02;
        self.cpu_to_spc = [0; 4];
        self.echo_pos = 0;
        self.echo_esa = 0;
        self.echo_edl = 0;
        self.pending_kon = 0;
        self.dsp_poll_toggle = false;
        self.hist_l = [0; 4];
        self.hist_r = [0; 4];
        self.noise_lfsr = 0x4000;
        self.global_env_counter = 0;
        self.echo_hist_l = [0; 8];
        self.echo_hist_r = [0; 8];
        self.echo_hist_idx = 0;
        self.resample_accum = 0.0;
        self.dsp_div = false;
        self.timer_targets = [0; 3];
        self.timer_prescale = [0; 2];
        self.timer_divs = [0; 3];
        self.timer_counters = [0; 3];
        self.samples.clear();
        for v in &mut self.voices {
            v.key_on = false;
            v.env = 0;
            v.env_mode = 3;
            v.kon_delay = 0;
        }
        self.cycle_accum = 0;
        self.timer_tick_accum = 0;
    }

    pub fn cpu_read_port(&self, port: usize) -> u8 {
        self.spc_to_cpu[port & 3]
    }

    pub fn cpu_write_port(&mut self, port: usize, val: u8) {
        self.cpu_to_spc[port & 3] = val;
    }

    pub fn drain_samples(&mut self, out: &mut Vec<i16>) {
        out.extend_from_slice(&self.samples);
        self.samples.clear();
    }

    /// Run SPC700 + S-DSP for `master_cycles` SNES master cycles (~21.477 MHz -> 1.024 MHz SPC).
    pub fn step_master_cycles(&mut self, master_cycles: u32) {
        self.cycle_accum += (master_cycles as i64) * 1_024_000;
        while self.cycle_accum >= 21_477_272 {
            let cyc = self.step_instruction();
            self.cycle_accum -= (cyc as i64) * 21_477_272;
            self.timer_tick_accum += cyc;
            while self.timer_tick_accum >= 16 {
                self.timer_tick_accum -= 16; // 64 kHz
                self.tick_timers_64khz();
                self.dsp_div = !self.dsp_div;
                if self.dsp_div {
                    self.step_dsp(); // 32 kHz DSP sample
                }
            }
        }
    }

    fn tick_timers_64khz(&mut self) {
        // Timer 2 runs at 64 kHz, Timers 0 & 1 at 8 kHz (every 8 ticks)
        if (self.control & 0x04) != 0 {
            self.timer_divs[2] = self.timer_divs[2].wrapping_add(1);
            if self.timer_divs[2] == self.timer_targets[2] {
                self.timer_divs[2] = 0;
                self.timer_counters[2] = (self.timer_counters[2] + 1) & 0x0F;
            }
        }
        // 8 kHz divider using timer_prescale[0..2] (0..8) feeding full 8-bit timer_divs[0..2]
        for t in 0..2 {
            if (self.control & (1 << t)) != 0 {
                self.timer_prescale[t] += 1;
                if self.timer_prescale[t] >= 8 {
                    self.timer_prescale[t] = 0;
                    self.timer_divs[t] = self.timer_divs[t].wrapping_add(1);
                    if self.timer_divs[t] == self.timer_targets[t] {
                        self.timer_divs[t] = 0;
                        self.timer_counters[t] = (self.timer_counters[t] + 1) & 0x0F;
                    }
                }
            }
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x00F0..=0x00FF => match addr {
                0x00F2 => self.dsp_addr,
                0x00F3 => self.dsp_regs[(self.dsp_addr & 0x7F) as usize],
                0x00F4..=0x00F7 => self.cpu_to_spc[(addr - 0x00F4) as usize],
                0x00FD..=0x00FF => {
                    let idx = (addr - 0x00FD) as usize;
                    let v = self.timer_counters[idx];
                    self.timer_counters[idx] = 0;
                    v
                }
                _ => self.ram[addr as usize],
            },
            0xFFC0..=0xFFFF if (self.control & 0x80) != 0 => IPL_ROM[(addr - 0xFFC0) as usize],
            _ => self.ram[addr as usize],
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x00F1 => {
                self.control = val;
                if (val & 0x10) != 0 {
                    self.cpu_to_spc[0] = 0;
                    self.cpu_to_spc[1] = 0;
                }
                if (val & 0x20) != 0 {
                    self.cpu_to_spc[2] = 0;
                    self.cpu_to_spc[3] = 0;
                }
                for t in 0..3 {
                    if (val & (1 << t)) == 0 {
                        if t < 2 {
                            self.timer_prescale[t] = 0;
                        }
                        self.timer_divs[t] = 0;
                        self.timer_counters[t] = 0;
                    }
                }
            }
            0x00F2 => self.dsp_addr = val,
            0x00F3 => {
                if (self.dsp_addr & 0x80) != 0 {
                    return;
                }
                let r = (self.dsp_addr & 0x7F) as usize;
                self.dsp_regs[r] = val;
                if r == 0x4C {
                    // Latch KON for S-DSP polling
                    self.pending_kon |= val;
                } else if r == 0x7C {
                    // Writing any value to ENDX clears it
                    self.dsp_regs[0x7C] = 0;
                } else if r == 0x6C && (val & 0x80) != 0 {
                    // S-DSP soft reset: silence and key off all voices
                    for v in 0..8 {
                        self.voices[v].key_on = false;
                        self.voices[v].env = 0;
                        self.voices[v].env_mode = 3;
                        self.voices[v].kon_delay = 0;
                    }
                }
            }
            0x00F4..=0x00F7 => self.spc_to_cpu[(addr - 0x00F4) as usize] = val,
            0x00FA..=0x00FC => self.timer_targets[(addr - 0x00FA) as usize] = val,
            _ => self.ram[addr as usize] = val,
        }
    }

    #[inline]
    fn dp_base(&self) -> u16 {
        if (self.psw & 0x20) != 0 { 0x0100 } else { 0x0000 }
    }

    #[inline]
    fn fetch(&mut self) -> u8 {
        let v = self.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    fn fetch16(&mut self) -> u16 {
        let lo = self.fetch() as u16;
        let hi = self.fetch() as u16;
        (hi << 8) | lo
    }

    #[inline]
    fn push(&mut self, val: u8) {
        self.write(0x0100 | (self.sp as u16), val);
        self.sp = self.sp.wrapping_sub(1);
    }

    #[inline]
    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.read(0x0100 | (self.sp as u16))
    }

    #[inline]
    fn set_zn(&mut self, val: u8) -> u8 {
        self.psw = (self.psw & !0x82)
            | (if val == 0 { 0x02 } else { 0 })
            | (val & 0x80);
        val
    }

    #[inline]
    fn set_zn16(&mut self, val: u16) -> u16 {
        self.psw = (self.psw & !0x82)
            | (if val == 0 { 0x02 } else { 0 })
            | (((val >> 8) as u8) & 0x80);
        val
    }

    #[inline]
    fn set_c(&mut self, cond: bool) {
        if cond {
            self.psw |= 0x01;
        } else {
            self.psw &= !0x01;
        }
    }

    fn adc8(&mut self, a: u8, b: u8) -> u8 {
        let c = (self.psw & 1) as u16;
        let sum = (a as u16) + (b as u16) + c;
        let res = sum as u8;
        self.set_c(sum > 0xFF);
        self.psw = (self.psw & !0x48)
            | (if ((!(a ^ b)) & (a ^ res) & 0x80) != 0 { 0x40 } else { 0 })
            | (if ((a & 0x0F) + (b & 0x0F) + (c as u8)) > 0x0F { 0x08 } else { 0 });
        self.set_zn(res)
    }

    fn sbc8(&mut self, a: u8, b: u8) -> u8 {
        self.adc8(a, b ^ 0xFF)
    }

    fn cmp8(&mut self, a: u8, b: u8) {
        self.set_c(a >= b);
        self.set_zn(a.wrapping_sub(b));
    }

    fn branch(&mut self, cond: bool) -> u32 {
        let off = self.fetch() as i8 as i16;
        if cond {
            self.pc = self.pc.wrapping_add_signed(off);
            4
        } else {
            2
        }
    }

    fn step_instruction(&mut self) -> u32 {
        let op = self.fetch();
        let dp = self.dp_base();
        match op {
            0x00 => 2, // NOP
            0x10 => self.branch((self.psw & 0x80) == 0), // BPL
            0x30 => self.branch((self.psw & 0x80) != 0), // BMI
            0x50 => self.branch((self.psw & 0x40) == 0), // BVC
            0x70 => self.branch((self.psw & 0x40) != 0), // BVS
            0x90 => self.branch((self.psw & 0x01) == 0), // BCC
            0xB0 => self.branch((self.psw & 0x01) != 0), // BCS
            0xD0 => self.branch((self.psw & 0x02) == 0), // BNE
            0xF0 => self.branch((self.psw & 0x02) != 0), // BEQ
            0x2F => self.branch(true),                    // BRA

            // Flags
            0x20 => { self.psw &= !0x20; 2 } // CLRP
            0x40 => { self.psw |= 0x20; 2 }  // SETP
            0x60 => { self.psw &= !0x01; 2 } // CLRC
            0x80 => { self.psw |= 0x01; 2 }  // SETC
            0xED => { self.psw ^= 0x01; 3 }  // NOTC
            0xE0 => { self.psw &= !0x48; 2 } // CLRV
            0xA0 => { self.psw |= 0x04; 2 }  // EI
            0xC0 => { self.psw &= !0x04; 2 } // DI

            // Transfers
            0x5D => { self.x = self.set_zn(self.a); 2 }
            0x7D => { self.a = self.set_zn(self.x); 2 }
            0xFD => { self.y = self.set_zn(self.a); 2 }
            0xDD => { self.a = self.set_zn(self.y); 2 }
            0x9D => { self.x = self.set_zn(self.sp); 2 }
            0xBD => { self.sp = self.x; 2 }

            // Stack
            0x2D => { self.push(self.a); 4 }
            0x4D => { self.push(self.x); 4 }
            0x6D => { self.push(self.y); 4 }
            0x0D => { self.push(self.psw); 4 }
            0xAE => { self.a = self.pop(); 4 }
            0xCE => { self.x = self.pop(); 4 }
            0xEE => { self.y = self.pop(); 4 }
            0x8E => { self.psw = self.pop(); 4 }

            // Jumps & Calls
            0x5F => { self.pc = self.fetch16(); 3 }
            0x1F => {
                let ptr = self.fetch16().wrapping_add(self.x as u16);
                let lo = self.read(ptr) as u16;
                let hi = self.read(ptr.wrapping_add(1)) as u16;
                self.pc = (hi << 8) | lo;
                6
            }
            0x3F => {
                let target = self.fetch16();
                self.push((self.pc >> 8) as u8);
                self.push(self.pc as u8);
                self.pc = target;
                8
            }
            0x6F => {
                let lo = self.pop() as u16;
                let hi = self.pop() as u16;
                self.pc = (hi << 8) | lo;
                5
            }
            0x7F => {
                self.psw = self.pop();
                let lo = self.pop() as u16;
                let hi = self.pop() as u16;
                self.pc = (hi << 8) | lo;
                6
            }

            // MOV A, ...
            0xE8 => { let v = self.fetch(); self.a = self.set_zn(v); 2 }
            0xE6 => { let v = self.read(dp | self.x as u16); self.a = self.set_zn(v); 3 }
            0xBF => {
                let v = self.read(dp | self.x as u16);
                self.x = self.x.wrapping_add(1);
                self.a = self.set_zn(v);
                4
            }
            0xE4 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.set_zn(v); 3 }
            0xF4 => { let a = dp | self.fetch().wrapping_add(self.x) as u16; let v = self.read(a); self.a = self.set_zn(v); 4 }
            0xE5 => { let a = self.fetch16(); let v = self.read(a); self.a = self.set_zn(v); 4 }
            0xF5 => { let a = self.fetch16().wrapping_add(self.x as u16); let v = self.read(a); self.a = self.set_zn(v); 5 }
            0xF6 => { let a = self.fetch16().wrapping_add(self.y as u16); let v = self.read(a); self.a = self.set_zn(v); 5 }
            0xE7 => {
                let off = self.fetch().wrapping_add(self.x);
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let a = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                let v = self.read(a);
                self.a = self.set_zn(v);
                6
            }
            0xF7 => {
                let off = self.fetch();
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let base = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                let v = self.read(base.wrapping_add(self.y as u16));
                self.a = self.set_zn(v);
                6
            }

            // MOV X / Y
            0xCD => { let v = self.fetch(); self.x = self.set_zn(v); 2 }
            0xF8 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.x = self.set_zn(v); 3 }
            0xF9 => { let a = dp | self.fetch().wrapping_add(self.y) as u16; let v = self.read(a); self.x = self.set_zn(v); 4 }
            0xE9 => { let a = self.fetch16(); let v = self.read(a); self.x = self.set_zn(v); 4 }
            0x8D => { let v = self.fetch(); self.y = self.set_zn(v); 2 }
            0xEB => { let a = dp | self.fetch() as u16; let v = self.read(a); self.y = self.set_zn(v); 3 }
            0xFB => { let a = dp | self.fetch().wrapping_add(self.x) as u16; let v = self.read(a); self.y = self.set_zn(v); 4 }
            0xEC => { let a = self.fetch16(); let v = self.read(a); self.y = self.set_zn(v); 4 }

            // MOV ..., A / X / Y / #imm
            0xC6 => { self.write(dp | self.x as u16, self.a); 4 }
            0xAF => { self.write(dp | self.x as u16, self.a); self.x = self.x.wrapping_add(1); 4 }
            0xC4 => { let a = dp | self.fetch() as u16; self.write(a, self.a); 4 }
            0xD4 => { let a = dp | self.fetch().wrapping_add(self.x) as u16; self.write(a, self.a); 5 }
            0xC5 => { let a = self.fetch16(); self.write(a, self.a); 5 }
            0xD5 => { let a = self.fetch16().wrapping_add(self.x as u16); self.write(a, self.a); 6 }
            0xD6 => { let a = self.fetch16().wrapping_add(self.y as u16); self.write(a, self.a); 6 }
            0xC7 => {
                let off = self.fetch().wrapping_add(self.x);
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let a = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                self.write(a, self.a);
                7
            }
            0xD7 => {
                let off = self.fetch();
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let base = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                self.write(base.wrapping_add(self.y as u16), self.a);
                7
            }
            0xD8 => { let a = dp | self.fetch() as u16; self.write(a, self.x); 4 }
            0xD9 => { let a = dp | self.fetch().wrapping_add(self.y) as u16; self.write(a, self.x); 5 }
            0xC9 => { let a = self.fetch16(); self.write(a, self.x); 5 }
            0xCB => { let a = dp | self.fetch() as u16; self.write(a, self.y); 4 }
            0xDB => { let a = dp | self.fetch().wrapping_add(self.x) as u16; self.write(a, self.y); 5 }
            0xCC => { let a = self.fetch16(); self.write(a, self.y); 5 }
            0x8F => {
                let val = self.fetch();
                let dst = dp | self.fetch() as u16;
                self.write(dst, val);
                5
            }
            0xFA => {
                let src = dp | self.fetch() as u16;
                let dst = dp | self.fetch() as u16;
                let v = self.read(src);
                self.write(dst, v);
                5
            }

            // 16-bit MOVW YA, dp / MOVW dp, YA
            0xBA => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                self.a = self.read(a0);
                self.y = self.read(a1);
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                self.set_zn16(ya);
                5
            }
            0xDA => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                self.write(a0, self.a);
                self.write(a1, self.y);
                5
            }
            0x3A => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                let lo = self.read(a0) as u16;
                let hi = self.read(a1) as u16;
                let val = ((hi << 8) | lo).wrapping_add(1);
                self.write(a0, val as u8);
                self.write(a1, (val >> 8) as u8);
                self.set_zn16(val);
                6
            }
            0x1A => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                let lo = self.read(a0) as u16;
                let hi = self.read(a1) as u16;
                let val = ((hi << 8) | lo).wrapping_sub(1);
                self.write(a0, val as u8);
                self.write(a1, (val >> 8) as u8);
                self.set_zn16(val);
                6
            }
            0x5A => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let val = (self.read(a0) as u16) | ((self.read(a1) as u16) << 8);
                self.set_c(ya >= val);
                self.set_zn16(ya.wrapping_sub(val));
                4
            }
            0x7A => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let val = (self.read(a0) as u16) | ((self.read(a1) as u16) << 8);
                let sum = (ya as u32) + (val as u32);
                self.set_c(sum > 0xFFFF);
                let res = sum as u16;
                self.psw = (self.psw & !0x48)
                    | (if ((!(ya ^ val)) & (ya ^ res) & 0x8000) != 0 { 0x40 } else { 0 })
                    | (if ((ya & 0x0FFF) + (val & 0x0FFF)) > 0x0FFF { 0x08 } else { 0 });
                self.a = res as u8;
                self.y = (res >> 8) as u8;
                self.set_zn16(res);
                5
            }
            0x9A => {
                let off = self.fetch();
                let a0 = dp | off as u16;
                let a1 = dp | off.wrapping_add(1) as u16;
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let val = (self.read(a0) as u16) | ((self.read(a1) as u16) << 8);
                let diff = (ya as i32) - (val as i32);
                self.set_c(diff >= 0);
                let res = diff as u16;
                self.psw = (self.psw & !0x48)
                    | (if ((ya ^ val) & (ya ^ res) & 0x8000) != 0 { 0x40 } else { 0 })
                    | (if (ya & 0x0FFF) >= (val & 0x0FFF) { 0x08 } else { 0 });
                self.a = res as u8;
                self.y = (res >> 8) as u8;
                self.set_zn16(res);
                5
            }

            // ALU A, #imm / dp / abs
            0x08 => { let v = self.fetch(); self.a = self.set_zn(self.a | v); 2 }
            0x04 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.set_zn(self.a | v); 3 }
            0x05 => { let a = self.fetch16(); let v = self.read(a); self.a = self.set_zn(self.a | v); 4 }
            0x28 => { let v = self.fetch(); self.a = self.set_zn(self.a & v); 2 }
            0x24 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.set_zn(self.a & v); 3 }
            0x25 => { let a = self.fetch16(); let v = self.read(a); self.a = self.set_zn(self.a & v); 4 }
            0x48 => { let v = self.fetch(); self.a = self.set_zn(self.a ^ v); 2 }
            0x44 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.set_zn(self.a ^ v); 3 }
            0x45 => { let a = self.fetch16(); let v = self.read(a); self.a = self.set_zn(self.a ^ v); 4 }
            0x68 => { let v = self.fetch(); self.cmp8(self.a, v); 2 }
            0x78 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let v = self.read(a);
                self.cmp8(v, imm);
                5
            }
            0x18 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let r = self.read(a) | imm;
                let v = self.set_zn(r);
                self.write(a, v);
                5
            }
            0x38 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let r = self.read(a) & imm;
                let v = self.set_zn(r);
                self.write(a, v);
                5
            }
            0x58 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let r = self.read(a) ^ imm;
                let v = self.set_zn(r);
                self.write(a, v);
                5
            }
            0x98 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let cur = self.read(a);
                let v = self.adc8(cur, imm);
                self.write(a, v);
                5
            }
            0xB8 => {
                let imm = self.fetch();
                let a = dp | self.fetch() as u16;
                let cur = self.read(a);
                let v = self.sbc8(cur, imm);
                self.write(a, v);
                5
            }
            0x64 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.cmp8(self.a, v); 3 }
            0x65 => { let a = self.fetch16(); let v = self.read(a); self.cmp8(self.a, v); 4 }
            // Indexed / indirect ALU A, ... (OR, AND, EOR, CMP, ADC, SBC)
            0x06 | 0x26 | 0x46 | 0x66 | 0x86 | 0xA6 => {
                let v = self.read(dp | self.x as u16);
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                3
            }
            0x14 | 0x34 | 0x54 | 0x74 | 0x94 | 0xB4 => {
                let a = dp | self.fetch().wrapping_add(self.x) as u16;
                let v = self.read(a);
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                4
            }
            0x15 | 0x35 | 0x55 | 0x75 | 0x95 | 0xB5 => {
                let a = self.fetch16().wrapping_add(self.x as u16);
                let v = self.read(a);
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                5
            }
            0x16 | 0x36 | 0x56 | 0x76 | 0x96 | 0xB6 => {
                let a = self.fetch16().wrapping_add(self.y as u16);
                let v = self.read(a);
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                5
            }
            0x07 | 0x27 | 0x47 | 0x67 | 0x87 | 0xA7 => {
                let off = self.fetch().wrapping_add(self.x);
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let a = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                let v = self.read(a);
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                6
            }
            0x17 | 0x37 | 0x57 | 0x77 | 0x97 | 0xB7 => {
                let off = self.fetch();
                let ptr0 = dp | off as u16;
                let ptr1 = dp | off.wrapping_add(1) as u16;
                let base = (self.read(ptr0) as u16) | ((self.read(ptr1) as u16) << 8);
                let v = self.read(base.wrapping_add(self.y as u16));
                match op >> 5 {
                    0 => self.a = self.set_zn(self.a | v),
                    1 => self.a = self.set_zn(self.a & v),
                    2 => self.a = self.set_zn(self.a ^ v),
                    3 => self.cmp8(self.a, v),
                    4 => self.a = self.adc8(self.a, v),
                    _ => self.a = self.sbc8(self.a, v),
                }
                6
            }
            0x09 | 0x29 | 0x49 | 0x69 | 0x89 | 0xA9 => {
                let src = dp | self.fetch() as u16;
                let dst = dp | self.fetch() as u16;
                let sv = self.read(src);
                let dv = self.read(dst);
                match op >> 5 {
                    0 => { let r = self.set_zn(dv | sv); self.write(dst, r); }
                    1 => { let r = self.set_zn(dv & sv); self.write(dst, r); }
                    2 => { let r = self.set_zn(dv ^ sv); self.write(dst, r); }
                    3 => self.cmp8(dv, sv),
                    4 => { let r = self.adc8(dv, sv); self.write(dst, r); }
                    _ => { let r = self.sbc8(dv, sv); self.write(dst, r); }
                }
                6
            }
            0x19 | 0x39 | 0x59 | 0x79 | 0x99 | 0xB9 => {
                let sv = self.read(dp | self.y as u16);
                let dst = dp | self.x as u16;
                let dv = self.read(dst);
                match op >> 5 {
                    0 => { let r = self.set_zn(dv | sv); self.write(dst, r); }
                    1 => { let r = self.set_zn(dv & sv); self.write(dst, r); }
                    2 => { let r = self.set_zn(dv ^ sv); self.write(dst, r); }
                    3 => self.cmp8(dv, sv),
                    4 => { let r = self.adc8(dv, sv); self.write(dst, r); }
                    _ => { let r = self.sbc8(dv, sv); self.write(dst, r); }
                }
                5
            }
            0xC8 => { let v = self.fetch(); self.cmp8(self.x, v); 2 }
            0x3E => { let a = dp | self.fetch() as u16; let v = self.read(a); self.cmp8(self.x, v); 3 }
            0x1E => { let a = self.fetch16(); let v = self.read(a); self.cmp8(self.x, v); 4 }
            0xAD => { let v = self.fetch(); self.cmp8(self.y, v); 2 }
            0x7E => { let a = dp | self.fetch() as u16; let v = self.read(a); self.cmp8(self.y, v); 3 }
            0x5E => { let a = self.fetch16(); let v = self.read(a); self.cmp8(self.y, v); 4 }
            0x88 => { let v = self.fetch(); self.a = self.adc8(self.a, v); 2 }
            0x84 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.adc8(self.a, v); 3 }
            0x85 => { let a = self.fetch16(); let v = self.read(a); self.a = self.adc8(self.a, v); 4 }
            0xA8 => { let v = self.fetch(); self.a = self.sbc8(self.a, v); 2 }
            0xA4 => { let a = dp | self.fetch() as u16; let v = self.read(a); self.a = self.sbc8(self.a, v); 3 }
            0xA5 => { let a = self.fetch16(); let v = self.read(a); self.a = self.sbc8(self.a, v); 4 }

            // INC / DEC / DBNZ
            0xBC => { self.a = self.set_zn(self.a.wrapping_add(1)); 2 }
            0x9C => { self.a = self.set_zn(self.a.wrapping_sub(1)); 2 }
            0x3D => { self.x = self.set_zn(self.x.wrapping_add(1)); 2 }
            0x1D => { self.x = self.set_zn(self.x.wrapping_sub(1)); 2 }
            0xFC => { self.y = self.set_zn(self.y.wrapping_add(1)); 2 }
            0xDC => { self.y = self.set_zn(self.y.wrapping_sub(1)); 2 }
            0xAB => { let a = dp | self.fetch() as u16; let r = self.read(a).wrapping_add(1); let v = self.set_zn(r); self.write(a, v); 4 }
            0xBB => { let a = dp | self.fetch().wrapping_add(self.x) as u16; let r = self.read(a).wrapping_add(1); let v = self.set_zn(r); self.write(a, v); 5 }
            0xAC => { let a = self.fetch16(); let r = self.read(a).wrapping_add(1); let v = self.set_zn(r); self.write(a, v); 5 }
            0x8B => { let a = dp | self.fetch() as u16; let r = self.read(a).wrapping_sub(1); let v = self.set_zn(r); self.write(a, v); 4 }
            0x9B => { let a = dp | self.fetch().wrapping_add(self.x) as u16; let r = self.read(a).wrapping_sub(1); let v = self.set_zn(r); self.write(a, v); 5 }
            0x8C => { let a = self.fetch16(); let r = self.read(a).wrapping_sub(1); let v = self.set_zn(r); self.write(a, v); 5 }
            0x2E => {
                let a = dp | self.fetch() as u16;
                let v = self.read(a);
                self.branch(self.a != v) + 3
            }
            0xDE => {
                let a = dp | self.fetch().wrapping_add(self.x) as u16;
                let v = self.read(a);
                self.branch(self.a != v) + 4
            }
            0x9F => {
                self.a = self.set_zn(self.a.rotate_left(4));
                5
            }
            0xFE => { self.y = self.y.wrapping_sub(1); self.branch(self.y != 0) + 2 }
            0x6E => {
                let a = dp | self.fetch() as u16;
                let v = self.read(a).wrapping_sub(1);
                self.write(a, v);
                self.branch(v != 0) + 3
            }

            // Shifts & MUL/DIV
            0x1C => { self.set_c((self.a & 0x80) != 0); self.a = self.set_zn(self.a << 1); 2 }
            0x5C => { self.set_c((self.a & 0x01) != 0); self.a = self.set_zn(self.a >> 1); 2 }
            0x3C => { let c = self.psw & 1; self.set_c((self.a & 0x80) != 0); self.a = self.set_zn((self.a << 1) | c); 2 }
            0x7C => { let c = (self.psw & 1) << 7; self.set_c((self.a & 0x01) != 0); self.a = self.set_zn((self.a >> 1) | c); 2 }
            0x0B | 0x1B | 0x0C => {
                let a = match op {
                    0x0B => dp | self.fetch() as u16,
                    0x1B => dp | self.fetch().wrapping_add(self.x) as u16,
                    _ => self.fetch16(),
                };
                let v = self.read(a);
                self.set_c((v & 0x80) != 0);
                let r = self.set_zn(v << 1);
                self.write(a, r);
                if op == 0x0B { 4 } else { 5 }
            }
            0x4B | 0x5B | 0x4C => {
                let a = match op {
                    0x4B => dp | self.fetch() as u16,
                    0x5B => dp | self.fetch().wrapping_add(self.x) as u16,
                    _ => self.fetch16(),
                };
                let v = self.read(a);
                self.set_c((v & 0x01) != 0);
                let r = self.set_zn(v >> 1);
                self.write(a, r);
                if op == 0x4B { 4 } else { 5 }
            }
            0x2B | 0x3B | 0x2C => {
                let a = match op {
                    0x2B => dp | self.fetch() as u16,
                    0x3B => dp | self.fetch().wrapping_add(self.x) as u16,
                    _ => self.fetch16(),
                };
                let v = self.read(a);
                let c = self.psw & 1;
                self.set_c((v & 0x80) != 0);
                let r = self.set_zn((v << 1) | c);
                self.write(a, r);
                if op == 0x2B { 4 } else { 5 }
            }
            0x6B | 0x7B | 0x6C => {
                let a = match op {
                    0x6B => dp | self.fetch() as u16,
                    0x7B => dp | self.fetch().wrapping_add(self.x) as u16,
                    _ => self.fetch16(),
                };
                let v = self.read(a);
                let c = (self.psw & 1) << 7;
                self.set_c((v & 0x01) != 0);
                let r = self.set_zn((v >> 1) | c);
                self.write(a, r);
                if op == 0x6B { 4 } else { 5 }
            }
            0x0E | 0x4E => {
                let a = self.fetch16();
                let v = self.read(a);
                self.set_zn(self.a.wrapping_sub(v));
                let r = if op == 0x0E { v | self.a } else { v & !self.a };
                self.write(a, r);
                6
            }
            0x0A | 0x2A | 0x4A | 0x6A | 0x8A | 0xAA | 0xCA | 0xEA => {
                let raw = self.fetch16();
                let addr = raw & 0x1FFF;
                let bit = (raw >> 13) as u8;
                let v = self.read(addr);
                let b = ((v >> bit) & 1) != 0;
                let c = (self.psw & 1) != 0;
                match op {
                    0x0A => self.set_c(c | b),
                    0x2A => self.set_c(c | !b),
                    0x4A => self.set_c(c & b),
                    0x6A => self.set_c(c & !b),
                    0x8A => self.set_c(c ^ b),
                    0xAA => self.set_c(b),
                    0xCA => {
                        let nv = if c { v | (1 << bit) } else { v & !(1 << bit) };
                        self.write(addr, nv);
                    }
                    _ => self.write(addr, v ^ (1 << bit)),
                }
                5
            }
            0xCF => {
                let prod = (self.y as u16) * (self.a as u16);
                self.a = prod as u8;
                self.y = self.set_zn((prod >> 8) as u8);
                9
            }
            0x9E => {
                let mut ya = ((self.y as u32) << 8) | (self.a as u32);
                let x = self.x as u32;
                self.psw &= !0x48;
                if (self.y & 0x0F) >= (self.x & 0x0F) {
                    self.psw |= 0x08;
                }
                if self.y >= self.x {
                    self.psw |= 0x40;
                }
                if (self.y as u32) >= 2 * x {
                    // Hardware 9-step shift-and-subtract overflow behavior
                    for _ in 0..9 {
                        ya <<= 1;
                        if (ya & 0x20000) != 0 {
                            ya = (ya & 0x1FFFF) | 1;
                        }
                        if ya >= (x << 9) {
                            ya ^= 1;
                        }
                        if (ya & 1) != 0 {
                            ya = ya.wrapping_sub(x << 9);
                        }
                    }
                    self.a = (ya & 0xFF) as u8;
                    self.y = ((ya >> 9) & 0xFF) as u8;
                } else {
                    self.a = (ya / x) as u8;
                    self.y = (ya % x) as u8;
                }
                self.set_zn(self.a);
                12
            }

            // Bit ops (SET1/CLR1/BBS/BBC)
            op if (op & 0x1F) == 0x02 => {
                let bit = op >> 5;
                let a = dp | self.fetch() as u16;
                let v = self.read(a) | (1 << bit);
                self.write(a, v);
                4
            }
            op if (op & 0x1F) == 0x12 => {
                let bit = op >> 5;
                let a = dp | self.fetch() as u16;
                let v = self.read(a) & !(1 << bit);
                self.write(a, v);
                4
            }
            op if (op & 0x1F) == 0x03 => {
                let bit = op >> 5;
                let a = dp | self.fetch() as u16;
                let v = self.read(a);
                self.branch((v & (1 << bit)) != 0) + 3
            }
            op if (op & 0x1F) == 0x13 => {
                let bit = op >> 5;
                let a = dp | self.fetch() as u16;
                let v = self.read(a);
                self.branch((v & (1 << bit)) == 0) + 3
            }

            // PCALL / TCALL
            0x4F => {
                let off = self.fetch() as u16;
                self.push((self.pc >> 8) as u8);
                self.push(self.pc as u8);
                self.pc = 0xFF00 | off;
                6
            }
            op if (op & 0x0F) == 0x01 => {
                let idx = (op >> 4) as u16;
                let vec = 0xFFDE - idx * 2;
                self.push((self.pc >> 8) as u8);
                self.push(self.pc as u8);
                let lo = self.read(vec) as u16;
                let hi = self.read(vec + 1) as u16;
                self.pc = (hi << 8) | lo;
                8
            }

            0x0F => {
                // BRK
                self.push((self.pc >> 8) as u8);
                self.push(self.pc as u8);
                self.push(self.psw);
                self.psw = (self.psw | 0x10) & !0x04;
                let lo = self.read(0xFFDE) as u16;
                let hi = self.read(0xFFDF) as u16;
                self.pc = (hi << 8) | lo;
                8
            }
            0xDF => {
                // DAA A
                if (self.psw & 0x01) != 0 || self.a > 0x99 {
                    self.a = self.a.wrapping_add(0x60);
                    self.set_c(true);
                }
                if (self.psw & 0x08) != 0 || (self.a & 0x0F) > 0x09 {
                    self.a = self.a.wrapping_add(0x06);
                }
                self.set_zn(self.a);
                3
            }
            0xBE => {
                // DAS A
                if (self.psw & 0x01) == 0 || self.a > 0x99 {
                    self.a = self.a.wrapping_sub(0x60);
                    self.set_c(false);
                }
                if (self.psw & 0x08) == 0 || (self.a & 0x0F) > 0x09 {
                    self.a = self.a.wrapping_sub(0x06);
                }
                self.set_zn(self.a);
                3
            }
            0xEF | 0xFF => {
                // SLEEP / STOP
                self.pc = self.pc.wrapping_sub(1);
                3
            }

            _ => 2,
        }
    }

    fn key_on(&mut self, v: usize) {
        let dir = (self.dsp_regs[0x5D] as u16) << 8;
        let srcn = self.dsp_regs[v * 16 + 0x04] as u16;
        let entry = dir.wrapping_add(srcn.wrapping_mul(4));
        let start = (self.ram[entry as usize] as u16) | ((self.ram[entry.wrapping_add(1) as usize] as u16) << 8);
        let voice = &mut self.voices[v];
        voice.brr_addr = start;
        voice.brr_offset = 0;
        voice.pitch_pos = 0;
        voice.buf = [0; 20];
        voice.env = 0;
        voice.env_mode = 0;
        voice.env_counter = 0;
        voice.key_on = true;
        voice.end_flag = false;
        voice.stop_next_block = false;
        voice.kon_delay = 5;
        self.decode_brr_block(v);
    }

    fn decode_brr_block(&mut self, v: usize) {
        if self.voices[v].stop_next_block {
            self.voices[v].key_on = false;
            self.voices[v].env = 0;
            return;
        }
        // Shift last 4 samples of previous block into history slots 0..4
        for i in 0..4 {
            self.voices[v].buf[i] = self.voices[v].buf[16 + i];
        }
        let addr = self.voices[v].brr_addr as usize;
        let header = self.ram[addr & 0xFFFF];
        let shift = (header >> 4) & 0x0F;
        let filter = (header >> 2) & 0x03;
        self.voices[v].loop_flag = (header & 0x02) != 0;
        self.voices[v].end_flag = (header & 0x01) != 0;

        let mut out_idx = 4usize;
        for i in 0..8 {
            let byte = self.ram[(addr + 1 + i) & 0xFFFF];
            for nib_idx in 0..2 {
                let raw = if nib_idx == 0 {
                    (byte >> 4) as i8
                } else {
                    (byte & 0x0F) as i8
                };
                let signed = ((raw << 4) >> 4) as i32;
                let mut s = if shift <= 12 {
                    (signed << shift) >> 1
                } else if signed < 0 {
                    -2048
                } else {
                    0
                };
                let prev1 = self.voices[v].buf[out_idx - 1] as i32;
                let prev2 = self.voices[v].buf[out_idx - 2] as i32;
                s += match filter {
                    1 => prev1 + ((-prev1) >> 4),
                    2 => (prev1 << 1) + ((-prev1 * 3) >> 5) - prev2 + (prev2 >> 4),
                    3 => (prev1 << 1) + ((-prev1 * 13) >> 6) - prev2 + ((prev2 * 3) >> 4),
                    _ => 0,
                };
                let s15 = ((s.clamp(-32768, 32767) as i16) << 1) >> 1;
                self.voices[v].buf[out_idx] = s15;
                out_idx += 1;
            }
        }

        if self.voices[v].end_flag {
            self.dsp_regs[0x7C] |= 1 << v;
            if self.voices[v].loop_flag {
                let dir = (self.dsp_regs[0x5D] as u16) << 8;
                let srcn = self.dsp_regs[v * 16 + 0x04] as u16;
                let entry = dir.wrapping_add(srcn.wrapping_mul(4)).wrapping_add(2);
                self.voices[v].brr_addr =
                    (self.ram[entry as usize] as u16) | ((self.ram[entry.wrapping_add(1) as usize] as u16) << 8);
            } else {
                self.voices[v].stop_next_block = true;
            }
        } else {
            self.voices[v].brr_addr = self.voices[v].brr_addr.wrapping_add(9);
        }
    }

    fn step_dsp(&mut self) {
        const ENV_RATES: [u16; 32] = [
            0, 2048, 1536, 1280, 1024, 768, 640, 512,
            384, 320, 256, 192, 160, 128, 96, 80,
            64, 48, 40, 32, 24, 20, 16, 12,
            10, 8, 6, 5, 4, 3, 2, 1,
        ];
        let mut main_l = 0i32;
        let mut main_r = 0i32;
        let mut echo_l = 0i32;
        let mut echo_r = 0i32;
        let mut prev_out = 0i32;

        self.global_env_counter = self.global_env_counter.wrapping_add(1);
        if self.global_env_counter >= 0x7800 {
            self.global_env_counter = 0;
        }

        let nck = (self.dsp_regs[0x6C] & 0x1F) as usize;
        let noise_rate = ENV_RATES[nck];
        if noise_rate > 0 && (self.global_env_counter % noise_rate) == 0 {
            let fb = (self.noise_lfsr ^ (self.noise_lfsr >> 1)) & 1;
            self.noise_lfsr = (self.noise_lfsr >> 1) | (fb << 14);
        }
        let noise_sample = (((self.noise_lfsr << 1) >> 1) as i32) << 1;

        self.dsp_poll_toggle = !self.dsp_poll_toggle;
        if (self.dsp_regs[0x6C] & 0x80) != 0 {
            for v in 0..8 {
                self.voices[v].key_on = false;
                self.voices[v].env = 0;
                self.voices[v].env_mode = 3;
                self.voices[v].kon_delay = 0;
            }
            self.pending_kon = 0;
        } else if self.dsp_poll_toggle {
            let kon = self.pending_kon;
            self.pending_kon = 0;
            let kof = self.dsp_regs[0x5C];
            for v in 0..8 {
                if (kon & (1 << v)) != 0 {
                    self.dsp_regs[0x7C] &= !(1 << v);
                    self.key_on(v);
                } else if self.voices[v].kon_delay == 0 && (kof & (1 << v)) != 0 && self.voices[v].key_on {
                    self.voices[v].env_mode = 3;
                }
            }
        }

        let pmon = self.dsp_regs[0x2D];
        let non = self.dsp_regs[0x3D];
        let eon = self.dsp_regs[0x4D];

        for v in 0..8 {
            if !self.voices[v].key_on {
                self.dsp_regs[v * 16 + 0x08] = 0;
                self.dsp_regs[v * 16 + 0x09] = 0;
                prev_out = 0;
                continue;
            }
            let mut pitch = ((self.dsp_regs[v * 16 + 0x02] as u16)
                | (((self.dsp_regs[v * 16 + 0x03] & 0x3F) as u16) << 8)) as i32;
            if v > 0 && (pmon & (1 << v)) != 0 {
                pitch = (pitch + (((prev_out >> 5) * pitch) >> 10)).clamp(0, 0x3FFF);
            }
            let pitch = pitch as u32;
            let vol_l = self.dsp_regs[v * 16] as i8 as i32;
            let vol_r = self.dsp_regs[v * 16 + 1] as i8 as i32;
            let adsr1 = self.dsp_regs[v * 16 + 0x05];
            let adsr2 = self.dsp_regs[v * 16 + 0x06];
            let gain = self.dsp_regs[v * 16 + 0x07];

            // S-DSP ADSR / GAIN envelope
            let ec = self.global_env_counter;
            if self.voices[v].kon_delay > 0 {
                self.voices[v].env = 0;
            } else if self.voices[v].env_mode == 3 {
                self.voices[v].env = (self.voices[v].env - 8).max(0);
                if self.voices[v].env == 0 {
                    self.voices[v].key_on = false;
                }
            } else if (adsr1 & 0x80) != 0 {
                match self.voices[v].env_mode {
                    0 => {
                        let ar = ((adsr1 & 0x0F) * 2 + 1) as usize;
                        let period = ENV_RATES[ar.min(31)];
                        if period > 0 && ec % period == 0 {
                            self.voices[v].env += if ar == 31 { 1024 } else { 32 };
                            if self.voices[v].env >= 2047 {
                                self.voices[v].env = 2047;
                                self.voices[v].env_mode = 1;
                            }
                        }
                    }
                    1 => {
                        let dr = (((adsr1 >> 4) & 0x07) * 2 + 16) as usize;
                        let period = ENV_RATES[dr.min(31)];
                        let sl = (((adsr2 >> 5) & 0x07) as i32 + 1) * 256 - 1;
                        if period > 0 && ec % period == 0 {
                            self.voices[v].env -= ((self.voices[v].env - 1) >> 8) + 1;
                            if self.voices[v].env <= sl {
                                self.voices[v].env_mode = 2;
                            }
                        }
                    }
                    _ => {
                        let sr = (adsr2 & 0x1F) as usize;
                        let period = ENV_RATES[sr];
                        if period > 0 && ec % period == 0 {
                            self.voices[v].env -= ((self.voices[v].env - 1) >> 8) + 1;
                            if self.voices[v].env < 0 {
                                self.voices[v].env = 0;
                            }
                        }
                    }
                }
            } else if (gain & 0x80) == 0 {
                self.voices[v].env = ((gain & 0x7F) as i32) << 4;
            } else {
                let rate = ENV_RATES[(gain & 0x1F) as usize];
                if rate > 0 && ec % rate == 0 {
                    match (gain >> 5) & 0x03 {
                        0 => self.voices[v].env = (self.voices[v].env - 32).max(0),
                        1 => self.voices[v].env -= ((self.voices[v].env - 1) >> 8) + 1,
                        2 => self.voices[v].env = (self.voices[v].env + 32).min(2047),
                        _ => self.voices[v].env = (self.voices[v].env + if self.voices[v].env < 0x600 { 32 } else { 8 }).min(2047),
                    }
                }
            }

            let mut out = if (non & (1 << v)) != 0 {
                noise_sample
            } else {
                let idx = (self.voices[v].pitch_pos >> 4) as usize & 0xFF;
                let base = (self.voices[v].brr_offset as usize) & 15;
                let s0 = (self.voices[v].buf[base] as i32) << 1;
                let s1 = (self.voices[v].buf[base + 1] as i32) << 1;
                let s2 = (self.voices[v].buf[base + 2] as i32) << 1;
                let s3 = (self.voices[v].buf[base + 3] as i32) << 1;

                let mut g = (GAUSS_TABLE[255 - idx] as i32 * s0) >> 11;
                g += (GAUSS_TABLE[511 - idx] as i32 * s1) >> 11;
                g += (GAUSS_TABLE[256 + idx] as i32 * s2) >> 11;
                g = (g as i16) as i32;
                g += (GAUSS_TABLE[idx] as i32 * s3) >> 11;
                g.clamp(-32768, 32767) & !1
            };
            out = (out * self.voices[v].env) >> 11;
            prev_out = out;

            self.dsp_regs[v * 16 + 0x08] = (self.voices[v].env >> 4) as u8;
            self.dsp_regs[v * 16 + 0x09] = (out >> 8) as u8;

            main_l = (main_l + ((out * vol_l) >> 7)).clamp(-32768, 32767);
            main_r = (main_r + ((out * vol_r) >> 7)).clamp(-32768, 32767);
            if (eon & (1 << v)) != 0 {
                echo_l = (echo_l + ((out * vol_l) >> 7)).clamp(-32768, 32767);
                echo_r = (echo_r + ((out * vol_r) >> 7)).clamp(-32768, 32767);
            }

            if self.voices[v].kon_delay > 0 {
                self.voices[v].kon_delay -= 1;
            } else {
                let new_pos = (self.voices[v].pitch_pos as u32) + pitch;
                let steps = new_pos >> 12;
                self.voices[v].pitch_pos = (new_pos & 0xFFF) as u16;
                self.voices[v].brr_offset += steps as u16;
                if self.voices[v].brr_offset >= 16 {
                    self.voices[v].brr_offset -= 16;
                    self.decode_brr_block(v);
                }
            }
        }

        // Echo & 8-tap FIR filter (EDL latches when echo_pos == 0; ESA is live per S-DSP)
        if self.echo_pos == 0 {
            self.echo_edl = self.dsp_regs[0x7D] & 0x0F;
        }
        let esa = (self.dsp_regs[0x6D] as usize) << 8;
        let edl = self.echo_edl as usize;
        let echo_len = if edl == 0 { 4 } else { edl * 2048 };
        let e_addr = (esa + (self.echo_pos as usize)) & 0xFFFF;
        let e_in_l = i16::from_le_bytes([self.ram[e_addr], self.ram[(e_addr + 1) & 0xFFFF]]) as i32 >> 1;
        let e_in_r = i16::from_le_bytes([self.ram[(e_addr + 2) & 0xFFFF], self.ram[(e_addr + 3) & 0xFFFF]]) as i32 >> 1;
        self.echo_hist_l[self.echo_hist_idx] = e_in_l;
        self.echo_hist_r[self.echo_hist_idx] = e_in_r;
        let mut fir_l = 0i16;
        let mut fir_r = 0i16;
        for tap in 0..7 {
            let c = self.dsp_regs[tap * 16 + 0x0F] as i8 as i32;
            let h_idx = (self.echo_hist_idx + 1 + tap) & 7;
            fir_l = fir_l.wrapping_add(((self.echo_hist_l[h_idx] * c) >> 6) as i16);
            fir_r = fir_r.wrapping_add(((self.echo_hist_r[h_idx] * c) >> 6) as i16);
        }
        let c7 = self.dsp_regs[7 * 16 + 0x0F] as i8 as i32;
        let h_idx7 = self.echo_hist_idx;
        let fir_l = (fir_l as i32 + ((self.echo_hist_l[h_idx7] * c7) >> 6)).clamp(-32768, 32767) & !1;
        let fir_r = (fir_r as i32 + ((self.echo_hist_r[h_idx7] * c7) >> 6)).clamp(-32768, 32767) & !1;
        self.echo_hist_idx = (self.echo_hist_idx + 1) & 7;

        if (self.dsp_regs[0x6C] & 0x20) == 0 {
            let efb = self.dsp_regs[0x0D] as i8 as i32;
            let wb_l = ((echo_l + ((fir_l * efb) >> 7)).clamp(-32768, 32767) & !1) as i16;
            let wb_r = ((echo_r + ((fir_r * efb) >> 7)).clamp(-32768, 32767) & !1) as i16;
            let lb = wb_l.to_le_bytes();
            let rb = wb_r.to_le_bytes();
            self.ram[e_addr] = lb[0];
            self.ram[(e_addr + 1) & 0xFFFF] = lb[1];
            self.ram[(e_addr + 2) & 0xFFFF] = rb[0];
            self.ram[(e_addr + 3) & 0xFFFF] = rb[1];
        }
        self.echo_pos = ((self.echo_pos as usize + 4) % echo_len) as u16;

        let mvol_l = self.dsp_regs[0x0C] as i8 as i32;
        let mvol_r = self.dsp_regs[0x1C] as i8 as i32;
        let evol_l = self.dsp_regs[0x2C] as i8 as i32;
        let evol_r = self.dsp_regs[0x3C] as i8 as i32;
        let out_l = (((main_l * mvol_l) >> 7) + ((fir_l * evol_l) >> 7)).clamp(-32768, 32767) as i16;
        let out_r = (((main_r * mvol_r) >> 7) + ((fir_r * evol_r) >> 7)).clamp(-32768, 32767) as i16;

        let muted = (self.dsp_regs[0x6C] & 0x40) != 0;
        let curr_l = if muted { 0 } else { out_l };
        let curr_r = if muted { 0 } else { out_r };
        self.hist_l = [self.hist_l[1], self.hist_l[2], self.hist_l[3], curr_l];
        self.hist_r = [self.hist_r[1], self.hist_r[2], self.hist_r[3], curr_r];

        const STEP_32K_PER_44K: f64 = 32_000.0 / 44_100.0;
        while self.resample_accum < 1.0 {
            let t = self.resample_accum;
            let il = Self::hermite(self.hist_l, t);
            let ir = Self::hermite(self.hist_r, t);
            self.samples.push(il);
            self.samples.push(ir);
            self.resample_accum += STEP_32K_PER_44K;
        }
        self.resample_accum -= 1.0;
    }

    #[inline]
    fn hermite(h: [i16; 4], t: f64) -> i16 {
        let y0 = h[0] as f64;
        let y1 = h[1] as f64;
        let y2 = h[2] as f64;
        let y3 = h[3] as f64;
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        (((c3 * t + c2) * t + c1) * t + c0)
            .round()
            .clamp(-32768.0, 32767.0) as i16
    }
}


