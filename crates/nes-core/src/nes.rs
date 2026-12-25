use emu_common::{Console, EmuError, JoypadState};
use serde::{Deserialize, Serialize};

use crate::apu::Apu;
use crate::cartridge::{Cartridge, CartridgeState};
use crate::cpu::{Cpu, CpuBus};
use crate::ppu::{Ppu, SCREEN_HEIGHT, SCREEN_WIDTH};

#[derive(Serialize, Deserialize)]
struct NesSnapshot {
    cpu: Cpu,
    ppu: Ppu,
    apu: Apu,
    ram: Vec<u8>,
    cart: CartridgeState,
    cpu_cycles: u64,
    frame_done: bool,
    open_bus: u8,
    ctrl_strobe: bool,
    ctrl_shift: [u8; 2],
}

struct NesBus<'a> {
    ram: &'a mut [u8],
    ppu: &'a mut Ppu,
    apu: &'a mut Apu,
    cart: &'a mut Cartridge,
    cpu_cycles: &'a mut u64,
    frame_done: &'a mut bool,
    open_bus: &'a mut u8,
    ctrl_state: &'a [JoypadState; 2],
    ctrl_strobe: &'a mut bool,
    ctrl_shift: &'a mut [u8; 2],
    in_dmc_dma: bool,
}

impl<'a> NesBus<'a> {
    fn tick(&mut self) {
        *self.cpu_cycles += 1;
        for _ in 0..3 {
            if self.ppu.tick(self.cart) {
                *self.frame_done = true;
            }
        }
        self.apu.tick();

        if !self.in_dmc_dma {
            if let Some(dmc_addr) = self.apu.dmc_dma_request() {
                self.in_dmc_dma = true;
                // 3-4 cycle DMC DMA stall
                self.tick();
                self.tick();
                let byte = self.raw_read(dmc_addr);
                self.tick();
                self.apu.dmc_dma_supply(byte);
                self.in_dmc_dma = false;
            }
        }
    }

    fn raw_read(&mut self, addr: u16) -> u8 {
        let val = match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize],
            0x2000..=0x3FFF => self.ppu.cpu_read(addr, self.cart),
            0x4015 => self.apu.read_status(),
            0x4016 => {
                if *self.ctrl_strobe {
                    (self.ctrl_state[0].to_nes_bits() & 1) | (*self.open_bus & 0xE0)
                } else {
                    let bit = self.ctrl_shift[0] & 1;
                    self.ctrl_shift[0] = (self.ctrl_shift[0] >> 1) | 0x80;
                    bit | (*self.open_bus & 0xE0)
                }
            }
            0x4017 => {
                if *self.ctrl_strobe {
                    (self.ctrl_state[1].to_nes_bits() & 1) | (*self.open_bus & 0xE0)
                } else {
                    let bit = self.ctrl_shift[1] & 1;
                    self.ctrl_shift[1] = (self.ctrl_shift[1] >> 1) | 0x80;
                    bit | (*self.open_bus & 0xE0)
                }
            }
            0x4000..=0x401F => *self.open_bus,
            _ => self.cart.cpu_read(addr).unwrap_or(*self.open_bus),
        };
        *self.open_bus = val;
        val
    }
}

impl<'a> CpuBus for NesBus<'a> {
    fn read(&mut self, addr: u16) -> u8 {
        self.tick();
        self.raw_read(addr)
    }

    fn write(&mut self, addr: u16, val: u8) {
        self.tick();
        *self.open_bus = val;
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize] = val,
            0x2000..=0x3FFF => self.ppu.cpu_write(addr, val, self.cart),
            0x4014 => {
                // OAM DMA: 513 cycles (+1 if on odd CPU cycle)
                let page = (val as u16) << 8;
                self.tick(); // halt cycle
                if (*self.cpu_cycles & 1) == 1 {
                    self.tick(); // alignment cycle
                }
                for i in 0..256u16 {
                    let b = self.read(page | i);
                    self.tick();
                    self.ppu.cpu_write(0x2004, b, self.cart);
                }
            }
            0x4016 => {
                let new_strobe = (val & 1) != 0;
                if *self.ctrl_strobe && !new_strobe {
                    self.ctrl_shift[0] = self.ctrl_state[0].to_nes_bits();
                    self.ctrl_shift[1] = self.ctrl_state[1].to_nes_bits();
                }
                *self.ctrl_strobe = new_strobe;
            }
            0x4000..=0x4017 => self.apu.write(addr, val),
            _ => self.cart.cpu_write(addr, val, *self.cpu_cycles),
        }
    }

    fn poll_nmi(&mut self) -> bool {
        if self.ppu.nmi_pending {
            self.ppu.nmi_pending = false;
            true
        } else {
            false
        }
    }

    fn poll_irq(&self) -> bool {
        self.cart.irq_pending() || self.apu.irq_pending()
    }
}

pub struct Nes {
    pub cpu: Cpu,
    pub ppu: Ppu,
    pub apu: Apu,
    pub ram: Vec<u8>,
    pub cart: Cartridge,
    pub cpu_cycles: u64,
    frame_done: bool,
    open_bus: u8,
    ctrl_state: [JoypadState; 2],
    ctrl_strobe: bool,
    ctrl_shift: [u8; 2],
}

impl Nes {
    pub fn from_ines(data: &[u8]) -> Result<Self, EmuError> {
        let cart = Cartridge::from_ines(data)?;
        let mut nes = Self {
            cpu: Cpu::new(),
            ppu: Ppu::new(),
            apu: Apu::new(),
            ram: vec![0; 2048],
            cart,
            cpu_cycles: 0,
            frame_done: false,
            open_bus: 0,
            ctrl_state: [JoypadState::default(); 2],
            ctrl_strobe: false,
            ctrl_shift: [0; 2],
        };
        nes.reset();
        Ok(nes)
    }

    pub fn step_instruction(&mut self) {
        let mut bus = NesBus {
            ram: &mut self.ram,
            ppu: &mut self.ppu,
            apu: &mut self.apu,
            cart: &mut self.cart,
            cpu_cycles: &mut self.cpu_cycles,
            frame_done: &mut self.frame_done,
            open_bus: &mut self.open_bus,
            ctrl_state: &self.ctrl_state,
            ctrl_strobe: &mut self.ctrl_strobe,
            ctrl_shift: &mut self.ctrl_shift,
            in_dmc_dma: false,
        };
        self.cpu.step(&mut bus);
    }
}

impl Console for Nes {
    fn screen_width(&self) -> usize {
        SCREEN_WIDTH
    }

    fn screen_height(&self) -> usize {
        SCREEN_HEIGHT
    }

    fn target_fps(&self) -> f64 {
        60.0988
    }

    fn console_name(&self) -> &'static str {
        "NES"
    }

    fn step_frame(&mut self) {
        self.frame_done = false;
        while !self.frame_done {
            self.step_instruction();
        }
    }

    fn reset(&mut self) {
        self.cart.reset();
        self.ppu.reset();
        self.apu.reset();
        let mut bus = NesBus {
            ram: &mut self.ram,
            ppu: &mut self.ppu,
            apu: &mut self.apu,
            cart: &mut self.cart,
            cpu_cycles: &mut self.cpu_cycles,
            frame_done: &mut self.frame_done,
            open_bus: &mut self.open_bus,
            ctrl_state: &self.ctrl_state,
            ctrl_strobe: &mut self.ctrl_strobe,
            ctrl_shift: &mut self.ctrl_shift,
            in_dmc_dma: false,
        };
        self.cpu.reset(&mut bus);
    }

    fn frame_buffer(&self) -> &[u32] {
        &self.ppu.framebuffer
    }

    fn drain_audio_samples(&mut self, out: &mut Vec<i16>) {
        self.apu.drain_samples(out);
    }

    fn set_controller(&mut self, port: usize, state: JoypadState) {
        if port < 2 {
            self.ctrl_state[port] = state;
        }
    }

    fn sram(&self) -> Option<&[u8]> {
        if self.cart.has_battery {
            Some(&self.cart.prg_ram)
        } else {
            None
        }
    }

    fn load_sram(&mut self, data: &[u8]) -> Result<(), EmuError> {
        let len = data.len().min(self.cart.prg_ram.len());
        self.cart.prg_ram[..len].copy_from_slice(&data[..len]);
        Ok(())
    }

    fn save_state(&self) -> Result<Vec<u8>, EmuError> {
        let snap = NesSnapshot {
            cpu: self.cpu.clone(),
            ppu: self.ppu.clone(),
            apu: self.apu.clone(),
            ram: self.ram.clone(),
            cart: self.cart.snapshot(),
            cpu_cycles: self.cpu_cycles,
            frame_done: self.frame_done,
            open_bus: self.open_bus,
            ctrl_strobe: self.ctrl_strobe,
            ctrl_shift: self.ctrl_shift,
        };
        bincode::serialize(&snap).map_err(|e| EmuError::SaveState(e.to_string()))
    }

    fn load_state(&mut self, data: &[u8]) -> Result<(), EmuError> {
        let snap: NesSnapshot =
            bincode::deserialize(data).map_err(|e| EmuError::SaveState(e.to_string()))?;
        let fb = std::mem::take(&mut self.ppu.framebuffer);
        self.cpu = snap.cpu;
        self.ppu = snap.ppu;
        self.ppu.framebuffer = fb;
        self.apu = snap.apu;
        if self.ram.len() == snap.ram.len() {
            self.ram.copy_from_slice(&snap.ram);
        }
        self.cart.restore(&snap.cart);
        self.cpu_cycles = snap.cpu_cycles;
        self.frame_done = snap.frame_done;
        self.open_bus = snap.open_bus;
        self.ctrl_strobe = snap.ctrl_strobe;
        self.ctrl_shift = snap.ctrl_shift;
        Ok(())
    }
}

