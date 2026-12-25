use thiserror::Error;

/// Standard 12-button controller state covering both NES (8 buttons) and SNES (12 buttons).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoypadState {
    pub b: bool,
    pub y: bool,
    pub select: bool,
    pub start: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub a: bool,
    pub x: bool,
    pub l: bool,
    pub r: bool,
}

impl JoypadState {
    /// NES standard 8-bit report order: A, B, Select, Start, Up, Down, Left, Right.
    pub fn to_nes_bits(&self) -> u8 {
        (self.a as u8)
            | ((self.b as u8) << 1)
            | ((self.select as u8) << 2)
            | ((self.start as u8) << 3)
            | ((self.up as u8) << 4)
            | ((self.down as u8) << 5)
            | ((self.left as u8) << 6)
            | ((self.right as u8) << 7)
    }

    /// SNES 16-bit auto-joypad report order (active high):
    /// Bit 15: B, 14: Y, 13: Select, 12: Start, 11: Up, 10: Down, 9: Left, 8: Right,
    /// Bit 7: A, 6: X, 5: L, 4: R, 3..0: 0.
    pub fn to_snes_bits(&self) -> u16 {
        ((self.b as u16) << 15)
            | ((self.y as u16) << 14)
            | ((self.select as u16) << 13)
            | ((self.start as u16) << 12)
            | ((self.up as u16) << 11)
            | ((self.down as u16) << 10)
            | ((self.left as u16) << 9)
            | ((self.right as u16) << 8)
            | ((self.a as u16) << 7)
            | ((self.x as u16) << 6)
            | ((self.l as u16) << 5)
            | ((self.r as u16) << 4)
    }
}

#[derive(Debug, Error)]
pub enum EmuError {
    #[error("ROM load error: {0}")]
    RomLoad(String),
    #[error("Unsupported mapper or hardware feature: {0}")]
    Unsupported(String),
    #[error("Save state error: {0}")]
    SaveState(String),
}

/// Core console interface implemented by both `nes-core` and `snes-core`.
pub trait Console {
    /// Native output width in pixels.
    fn screen_width(&self) -> usize;
    /// Native output height in pixels.
    fn screen_height(&self) -> usize;
    /// Target NTSC frame rate in Hz (e.g. 60.0988 for NES, 60.0985 for SNES).
    fn target_fps(&self) -> f64;
    /// Console display name for window title.
    fn console_name(&self) -> &'static str;

    /// Advance emulation by one full video frame.
    fn step_frame(&mut self);
    /// Reset console (soft reset).
    fn reset(&mut self);

    /// Read-only access to the current XRGB8888/ARGB8888 framebuffer (0x00RRGGBB per pixel).
    fn frame_buffer(&self) -> &[u32];

    /// Drain generated stereo PCM samples (interleaved L, R in i16 at 44100 Hz).
    fn drain_audio_samples(&mut self, out: &mut Vec<i16>);

    /// Update controller state for port 0 or 1.
    fn set_controller(&mut self, port: usize, state: JoypadState);

    /// Battery-backed SRAM access (for `.sav` persistence).
    fn sram(&self) -> Option<&[u8]>;
    fn load_sram(&mut self, data: &[u8]) -> Result<(), EmuError>;

    /// Serialize / deserialize full machine state.
    fn save_state(&self) -> Result<Vec<u8>, EmuError>;
    fn load_state(&mut self, data: &[u8]) -> Result<(), EmuError>;
}

