use serde::{Deserialize, Serialize};

const CPU_FREQ_NTSC: f64 = 1_789_773.0;
const SAMPLE_RATE: f64 = 44_100.0;

#[rustfmt::skip]
const LENGTH_TABLE: [u8; 32] = [
    10, 254, 20,  2, 40,  4, 80,  6, 160,  8, 60, 10, 14, 12, 26, 14,
    12,  16, 24, 18, 48, 20, 96, 22, 192, 24, 72, 26, 16, 28, 32, 30,
];

const DUTY_TABLE: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

const TRIANGLE_SEQ: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

const NOISE_PERIOD: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

const DMC_PERIOD: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];

#[derive(Clone, Default, Serialize, Deserialize)]
struct Envelope {
    start: bool,
    loop_flag: bool,
    constant: bool,
    period: u8,
    divider: u8,
    decay: u8,
}

impl Envelope {
    fn write(&mut self, val: u8) {
        self.loop_flag = (val & 0x20) != 0;
        self.constant = (val & 0x10) != 0;
        self.period = val & 0x0F;
    }

    fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.period;
        } else if self.divider == 0 {
            self.divider = self.period;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.loop_flag {
                self.decay = 15;
            }
        } else {
            self.divider -= 1;
        }
    }

    fn volume(&self) -> u8 {
        if self.constant {
            self.period
        } else {
            self.decay
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Pulse {
    is_pulse1: bool,
    enabled: bool,
    duty: u8,
    duty_pos: u8,
    timer_period: u16,
    timer_val: u16,
    length: u8,
    env: Envelope,
    sweep_enabled: bool,
    sweep_period: u8,
    sweep_negate: bool,
    sweep_shift: u8,
    sweep_reload: bool,
    sweep_div: u8,
}

impl Pulse {
    fn new(is_pulse1: bool) -> Self {
        Self {
            is_pulse1,
            ..Default::default()
        }
    }

    fn write(&mut self, reg: u16, val: u8) {
        match reg & 3 {
            0 => {
                self.duty = (val >> 6) & 3;
                self.env.write(val);
            }
            1 => {
                self.sweep_enabled = (val & 0x80) != 0;
                self.sweep_period = (val >> 4) & 7;
                self.sweep_negate = (val & 0x08) != 0;
                self.sweep_shift = val & 7;
                self.sweep_reload = true;
            }
            2 => {
                self.timer_period = (self.timer_period & 0x0700) | (val as u16);
            }
            3 => {
                self.timer_period = (self.timer_period & 0x00FF) | (((val as u16) & 7) << 8);
                if self.enabled {
                    self.length = LENGTH_TABLE[(val >> 3) as usize];
                }
                self.duty_pos = 0;
                self.env.start = true;
            }
            _ => {}
        }
    }

    fn sweep_target(&self) -> u16 {
        let delta = self.timer_period >> self.sweep_shift;
        if self.sweep_negate {
            let sub = if self.is_pulse1 { delta + 1 } else { delta };
            self.timer_period.saturating_sub(sub)
        } else {
            self.timer_period.saturating_add(delta)
        }
    }

    fn muted(&self) -> bool {
        self.timer_period < 8 || self.sweep_target() > 0x7FF
    }

    fn clock_timer(&mut self) {
        if self.timer_val == 0 {
            self.timer_val = self.timer_period;
            self.duty_pos = (self.duty_pos + 1) & 7;
        } else {
            self.timer_val -= 1;
        }
    }

    fn clock_length_sweep(&mut self) {
        if self.length > 0 && !self.env.loop_flag {
            self.length -= 1;
        }
        if self.sweep_div == 0 && self.sweep_enabled && self.sweep_shift > 0 && !self.muted() {
            self.timer_period = self.sweep_target();
        }
        if self.sweep_div == 0 || self.sweep_reload {
            self.sweep_div = self.sweep_period;
            self.sweep_reload = false;
        } else {
            self.sweep_div -= 1;
        }
    }

    fn output(&self) -> u8 {
        if !self.enabled || self.length == 0 || self.muted() {
            return 0;
        }
        if DUTY_TABLE[self.duty as usize][self.duty_pos as usize] != 0 {
            self.env.volume()
        } else {
            0
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Triangle {
    enabled: bool,
    control: bool,
    linear_load: u8,
    linear_counter: u8,
    linear_reload: bool,
    timer_period: u16,
    timer_val: u16,
    length: u8,
    seq_pos: u8,
}

impl Triangle {
    fn write(&mut self, reg: u16, val: u8) {
        match reg & 3 {
            0 => {
                self.control = (val & 0x80) != 0;
                self.linear_load = val & 0x7F;
            }
            2 => {
                self.timer_period = (self.timer_period & 0x0700) | (val as u16);
            }
            3 => {
                self.timer_period = (self.timer_period & 0x00FF) | (((val as u16) & 7) << 8);
                if self.enabled {
                    self.length = LENGTH_TABLE[(val >> 3) as usize];
                }
                self.linear_reload = true;
            }
            _ => {}
        }
    }

    fn clock_timer(&mut self) {
        if self.timer_val == 0 {
            self.timer_val = self.timer_period;
            if self.length > 0 && self.linear_counter > 0 && self.timer_period >= 2 {
                self.seq_pos = (self.seq_pos + 1) & 31;
            }
        } else {
            self.timer_val -= 1;
        }
    }

    fn clock_linear(&mut self) {
        if self.linear_reload {
            self.linear_counter = self.linear_load;
        } else if self.linear_counter > 0 {
            self.linear_counter -= 1;
        }
        if !self.control {
            self.linear_reload = false;
        }
    }

    fn clock_length(&mut self) {
        if self.length > 0 && !self.control {
            self.length -= 1;
        }
    }

    fn output(&self) -> u8 {
        if !self.enabled || self.length == 0 || self.linear_counter == 0 || self.timer_period < 2 {
            0
        } else {
            TRIANGLE_SEQ[self.seq_pos as usize]
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Noise {
    enabled: bool,
    mode: bool,
    timer_period: u16,
    timer_val: u16,
    length: u8,
    env: Envelope,
    lfsr: u16,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: false,
            timer_period: NOISE_PERIOD[0],
            timer_val: 0,
            length: 0,
            env: Envelope::default(),
            lfsr: 1,
        }
    }
}

impl Noise {
    fn write(&mut self, reg: u16, val: u8) {
        match reg & 3 {
            0 => self.env.write(val),
            2 => {
                self.mode = (val & 0x80) != 0;
                self.timer_period = NOISE_PERIOD[(val & 0x0F) as usize];
            }
            3 => {
                if self.enabled {
                    self.length = LENGTH_TABLE[(val >> 3) as usize];
                }
                self.env.start = true;
            }
            _ => {}
        }
    }

    fn clock_timer(&mut self) {
        if self.timer_val == 0 {
            self.timer_val = self.timer_period;
            let tap = if self.mode { 6 } else { 1 };
            let feedback = (self.lfsr & 1) ^ ((self.lfsr >> tap) & 1);
            self.lfsr = (self.lfsr >> 1) | (feedback << 14);
        } else {
            self.timer_val -= 1;
        }
    }

    fn clock_length(&mut self) {
        if self.length > 0 && !self.env.loop_flag {
            self.length -= 1;
        }
    }

    fn output(&self) -> u8 {
        if !self.enabled || self.length == 0 || (self.lfsr & 1) != 0 {
            0
        } else {
            self.env.volume()
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Dmc {
    enabled: bool,
    irq_enabled: bool,
    irq_pending: bool,
    loop_flag: bool,
    timer_period: u16,
    timer_val: u16,
    sample_addr: u16,
    sample_len: u16,
    cur_addr: u16,
    bytes_remaining: u16,
    shift_reg: u8,
    bits_remaining: u8,
    silence: bool,
    output_level: u8,
    sample_buffer: Option<u8>,
}

impl Dmc {
    fn write(&mut self, reg: u16, val: u8) {
        match reg & 3 {
            0 => {
                self.irq_enabled = (val & 0x80) != 0;
                if !self.irq_enabled {
                    self.irq_pending = false;
                }
                self.loop_flag = (val & 0x40) != 0;
                self.timer_period = DMC_PERIOD[(val & 0x0F) as usize];
            }
            1 => {
                self.output_level = val & 0x7F;
            }
            2 => {
                self.sample_addr = 0xC000 | ((val as u16) << 6);
            }
            3 => {
                self.sample_len = ((val as u16) << 4) | 1;
            }
            _ => {}
        }
    }

    fn restart(&mut self) {
        self.cur_addr = self.sample_addr;
        self.bytes_remaining = self.sample_len;
    }

    fn needs_dma(&self) -> Option<u16> {
        if self.sample_buffer.is_none() && self.bytes_remaining > 0 {
            Some(self.cur_addr)
        } else {
            None
        }
    }

    fn provide_dma_byte(&mut self, byte: u8) {
        self.sample_buffer = Some(byte);
        self.cur_addr = if self.cur_addr == 0xFFFF {
            0x8000
        } else {
            self.cur_addr + 1
        };
        self.bytes_remaining -= 1;
        if self.bytes_remaining == 0 {
            if self.loop_flag {
                self.restart();
            } else if self.irq_enabled {
                self.irq_pending = true;
            }
        }
    }

    fn clock_timer(&mut self) {
        if self.timer_val == 0 {
            self.timer_val = self.timer_period.saturating_sub(1);
            if !self.silence {
                if (self.shift_reg & 1) != 0 {
                    if self.output_level <= 125 {
                        self.output_level += 2;
                    }
                } else if self.output_level >= 2 {
                    self.output_level -= 2;
                }
            }
            self.shift_reg >>= 1;
            if self.bits_remaining == 0 {
                self.bits_remaining = 8;
                if let Some(b) = self.sample_buffer.take() {
                    self.silence = false;
                    self.shift_reg = b;
                } else {
                    self.silence = true;
                }
            }
            self.bits_remaining -= 1;
        } else {
            self.timer_val -= 1;
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Apu {
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
    noise: Noise,
    dmc: Dmc,
    frame_mode5: bool,
    frame_irq_inhibit: bool,
    frame_irq_pending: bool,
    frame_cycle: u32,
    even_cycle: bool,
    sample_accum: f64,
    hp_prev_in: f64,
    hp_prev_out: f64,
    #[serde(skip)]
    samples: Vec<i16>,
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}

impl Apu {
    pub fn new() -> Self {
        Self {
            pulse1: Pulse::new(true),
            pulse2: Pulse::new(false),
            triangle: Triangle::default(),
            noise: Noise::default(),
            dmc: Dmc::default(),
            frame_mode5: false,
            frame_irq_inhibit: false,
            frame_irq_pending: false,
            frame_cycle: 0,
            even_cycle: false,
            sample_accum: 0.0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            samples: Vec::with_capacity(2048),
        }
    }

    pub fn reset(&mut self) {
        self.write(0x4015, 0);
        self.frame_cycle = 0;
        self.frame_irq_pending = false;
        self.dmc.irq_pending = false;
    }

    pub fn irq_pending(&self) -> bool {
        self.frame_irq_pending || self.dmc.irq_pending
    }

    pub fn dmc_dma_request(&self) -> Option<u16> {
        self.dmc.needs_dma()
    }

    pub fn dmc_dma_supply(&mut self, byte: u8) {
        self.dmc.provide_dma_byte(byte);
    }

    pub fn read_status(&mut self) -> u8 {
        let mut s = 0u8;
        if self.pulse1.length > 0 {
            s |= 0x01;
        }
        if self.pulse2.length > 0 {
            s |= 0x02;
        }
        if self.triangle.length > 0 {
            s |= 0x04;
        }
        if self.noise.length > 0 {
            s |= 0x08;
        }
        if self.dmc.bytes_remaining > 0 {
            s |= 0x10;
        }
        if self.frame_irq_pending {
            s |= 0x40;
        }
        if self.dmc.irq_pending {
            s |= 0x80;
        }
        self.frame_irq_pending = false;
        s
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x4000..=0x4003 => self.pulse1.write(addr, val),
            0x4004..=0x4007 => self.pulse2.write(addr, val),
            0x4008..=0x400B => self.triangle.write(addr, val),
            0x400C..=0x400F => self.noise.write(addr, val),
            0x4010..=0x4013 => self.dmc.write(addr, val),
            0x4015 => {
                self.pulse1.enabled = (val & 0x01) != 0;
                if !self.pulse1.enabled {
                    self.pulse1.length = 0;
                }
                self.pulse2.enabled = (val & 0x02) != 0;
                if !self.pulse2.enabled {
                    self.pulse2.length = 0;
                }
                self.triangle.enabled = (val & 0x04) != 0;
                if !self.triangle.enabled {
                    self.triangle.length = 0;
                }
                self.noise.enabled = (val & 0x08) != 0;
                if !self.noise.enabled {
                    self.noise.length = 0;
                }
                self.dmc.enabled = (val & 0x10) != 0;
                self.dmc.irq_pending = false;
                if !self.dmc.enabled {
                    self.dmc.bytes_remaining = 0;
                } else if self.dmc.bytes_remaining == 0 {
                    self.dmc.restart();
                }
            }
            0x4017 => {
                self.frame_mode5 = (val & 0x80) != 0;
                self.frame_irq_inhibit = (val & 0x40) != 0;
                if self.frame_irq_inhibit {
                    self.frame_irq_pending = false;
                }
                self.frame_cycle = 0;
                if self.frame_mode5 {
                    self.clock_quarter();
                    self.clock_half();
                }
            }
            _ => {}
        }
    }

    fn clock_quarter(&mut self) {
        self.pulse1.env.clock();
        self.pulse2.env.clock();
        self.triangle.clock_linear();
        self.noise.env.clock();
    }

    fn clock_half(&mut self) {
        self.pulse1.clock_length_sweep();
        self.pulse2.clock_length_sweep();
        self.triangle.clock_length();
        self.noise.clock_length();
    }

    pub fn tick(&mut self) {
        self.even_cycle = !self.even_cycle;
        self.triangle.clock_timer();
        if self.even_cycle {
            self.pulse1.clock_timer();
            self.pulse2.clock_timer();
            self.noise.clock_timer();
            self.dmc.clock_timer();
        }

        // Frame counter (in CPU cycles)
        self.frame_cycle += 1;
        if !self.frame_mode5 {
            match self.frame_cycle {
                7457 | 22371 => self.clock_quarter(),
                14913 => {
                    self.clock_quarter();
                    self.clock_half();
                }
                29828 => {
                    if !self.frame_irq_inhibit {
                        self.frame_irq_pending = true;
                    }
                }
                29829 => {
                    self.clock_quarter();
                    self.clock_half();
                    if !self.frame_irq_inhibit {
                        self.frame_irq_pending = true;
                    }
                }
                29830 => {
                    if !self.frame_irq_inhibit {
                        self.frame_irq_pending = true;
                    }
                    self.frame_cycle = 0;
                }
                _ => {}
            }
        } else {
            match self.frame_cycle {
                7457 | 22371 => self.clock_quarter(),
                14913 | 37281 => {
                    self.clock_quarter();
                    self.clock_half();
                }
                37282 => self.frame_cycle = 0,
                _ => {}
            }
        }

        self.sample_accum += SAMPLE_RATE;
        if self.sample_accum >= CPU_FREQ_NTSC {
            self.sample_accum -= CPU_FREQ_NTSC;
            let raw = self.mix();
            // DC-blocking high-pass filter
            let hp = raw - self.hp_prev_in + 0.996 * self.hp_prev_out;
            self.hp_prev_in = raw;
            self.hp_prev_out = hp;
            let s = (hp * 26000.0).clamp(-32767.0, 32767.0) as i16;
            self.samples.push(s);
            self.samples.push(s);
        }
    }

    fn mix(&self) -> f64 {
        let p1 = self.pulse1.output() as f64;
        let p2 = self.pulse2.output() as f64;
        let t = self.triangle.output() as f64;
        let n = self.noise.output() as f64;
        let d = self.dmc.output_level as f64;

        let pulse_out = if p1 + p2 > 0.0 {
            95.88 / (8128.0 / (p1 + p2) + 100.0)
        } else {
            0.0
        };
        let tnd_sum = t / 8227.0 + n / 12241.0 + d / 22638.0;
        let tnd_out = if tnd_sum > 0.0 {
            159.79 / (1.0 / tnd_sum + 100.0)
        } else {
            0.0
        };
        pulse_out + tnd_out
    }

    pub fn drain_samples(&mut self, out: &mut Vec<i16>) {
        out.extend_from_slice(&self.samples);
        self.samples.clear();
    }
}

