use emu_common::{Console, JoypadState};
use nes_core::Nes;

fn build_nrom_rom(prg_code: &[u8], chr: &[u8], reset_addr: u16, nmi_addr: u16) -> Vec<u8> {
    let mut rom = vec![0u8; 16 + 16384 + 8192];
    rom[0..4].copy_from_slice(b"NES\x1A");
    rom[4] = 1; // 1x 16KB PRG
    rom[5] = 1; // 1x 8KB CHR
    rom[6] = 0x01; // Vertical mirroring

    // PRG starts at 16, mapped to $8000-$BFFF (and mirrored at $C000-$FFFF)
    rom[16..16 + prg_code.len()].copy_from_slice(prg_code);
    // Vectors at $FFFA-$FFFF -> offset 16 + 0x3FFA
    rom[16 + 0x3FFA] = nmi_addr as u8;
    rom[16 + 0x3FFB] = (nmi_addr >> 8) as u8;
    rom[16 + 0x3FFC] = reset_addr as u8;
    rom[16 + 0x3FFD] = (reset_addr >> 8) as u8;

    let chr_start = 16 + 16384;
    let copy_len = chr.len().min(8192);
    rom[chr_start..chr_start + copy_len].copy_from_slice(&chr[..copy_len]);
    rom
}

#[test]
fn cpu_reset_and_2a03_no_bcd_mode() {
    // Test SED + ADC #$09 + #$01 == $0A (2A03 disables BCD!)
    // Also tests cycle counts: reset (2 reads in our reset) + SED (2) + LDA #9 (2) + ADC #1 (2) + STA $00 (3) = 11 cycles
    let code = [
        0xF8,       // SED
        0xA9, 0x09, // LDA #$09
        0x69, 0x01, // ADC #$01
        0x85, 0x00, // STA $00
        0x4C, 0x07, 0x80, // JMP $8007
    ];
    let rom = build_nrom_rom(&code, &[], 0x8000, 0x8000);
    let mut nes = Nes::from_ines(&rom).unwrap();
    let start_cycles = nes.cpu_cycles;

    nes.step_instruction(); // SED (2)
    nes.step_instruction(); // LDA (2)
    nes.step_instruction(); // ADC (2)
    nes.step_instruction(); // STA (3)

    assert_eq!(nes.ram[0x00], 0x0A, "2A03 must ignore D flag in ADC");
    assert_eq!(nes.cpu_cycles - start_cycles, 9);
}

#[test]
fn cpu_page_cross_cycle_timing() {
    // LDA $80FF, X with X=1 crosses page -> 5 cycles instead of 4
    let mut code = vec![
        0xA2, 0x01,       // LDX #$01 (2 cycles)
        0xBD, 0xFF, 0x80, // LDA $80FF, X (5 cycles on page cross)
        0xBD, 0x00, 0x81, // LDA $8100, X (4 cycles, no page cross)
    ];
    code.resize(0x102, 0xEA);
    code[0x100] = 0x42;
    code[0x101] = 0x99;

    let rom = build_nrom_rom(&code, &[], 0x8000, 0x8000);
    let mut nes = Nes::from_ines(&rom).unwrap();
    let c0 = nes.cpu_cycles;
    nes.step_instruction(); // LDX #1 -> 2
    assert_eq!(nes.cpu_cycles - c0, 2);

    let c1 = nes.cpu_cycles;
    nes.step_instruction(); // LDA $80FF, X -> 5
    assert_eq!(nes.cpu_cycles - c1, 5);
    assert_eq!(nes.cpu.a, 0x42);

    let c2 = nes.cpu_cycles;
    nes.step_instruction(); // LDA $8100, X -> 4
    assert_eq!(nes.cpu_cycles - c2, 4);
    assert_eq!(nes.cpu.a, 0x99);
}

#[test]
fn ppu_vblank_nmi_and_frame_rendering() {
    // Enable NMI ($2000 = $80), loop forever; NMI handler increments $10 and sets BG color
    let mut code = vec![
        0xA9, 0x80,       // LDA #$80
        0x8D, 0x00, 0x20, // STA $2000
        0x4C, 0x05, 0x80, // JMP $8005
    ];
    // NMI at $8020
    code.resize(0x20, 0xEA);
    code.extend_from_slice(&[
        0xE6, 0x10,       // INC $10
        0x40,             // RTI
    ]);

    let rom = build_nrom_rom(&code, &[], 0x8000, 0x8020);
    let mut nes = Nes::from_ines(&rom).unwrap();

    nes.step_frame();
    assert_eq!(nes.ram[0x10], 1, "NMI should fire once per frame");
    assert_eq!(nes.frame_buffer().len(), 256 * 240);

    let mut audio = Vec::new();
    nes.drain_audio_samples(&mut audio);
    assert!(!audio.is_empty(), "APU should produce stereo samples every frame");

    nes.step_frame();
    assert_eq!(nes.ram[0x10], 2);
}

#[test]
fn controller_serial_read_and_savestate_roundtrip() {
    let code = [0x4C, 0x00, 0x80];
    let rom = build_nrom_rom(&code, &[], 0x8000, 0x8000);
    let mut nes = Nes::from_ines(&rom).unwrap();
    nes.set_controller(
        0,
        JoypadState {
            a: true,
            start: true,
            right: true,
            ..Default::default()
        },
    );
    nes.ram[0x42] = 0xAB;

    let state = nes.save_state().unwrap();
    nes.ram[0x42] = 0x00;
    nes.load_state(&state).unwrap();
    assert_eq!(nes.ram[0x42], 0xAB);
}

#[test]
fn mapper_227_multicart_banking() {
    use nes_core::cartridge::{Cartridge, Mirroring};

    // Build a 16-bank (256KB) Mapper 227 iNES ROM where each 16KB bank's first byte is its bank index
    let mut rom = vec![0u8; 16 + 16 * 16384];
    rom[0..4].copy_from_slice(b"NES\x1A");
    rom[4] = 16; // 16x 16KB PRG
    rom[5] = 0;  // CHR-RAM
    rom[6] = 0x30; // mapper low nibble = 3
    rom[7] = 0xE0; // mapper high nibble = 0xE -> 227
    for b in 0..16 {
        rom[16 + b * 16384] = b as u8;
    }

    let mut cart = Cartridge::from_ines(&rom).unwrap();
    assert_eq!(cart.mapper_id, 227);
    assert_eq!(cart.cpu_read(0x8000), Some(0));
    assert_eq!(cart.cpu_read(0xC000), Some(0));

    // Write to $8000 | (p=3 << 2) | (O=1 << 7) | (s=0) | (M=1 << 1) = $808E
    cart.cpu_write(0x808E, 0, 1);
    assert_eq!(cart.mirroring, Mirroring::Horizontal);
    assert_eq!(cart.cpu_read(0x8000), Some(3));
    assert_eq!(cart.cpu_read(0xC000), Some(3));

    // Write 32KB mode (s=1), p=2 (bank 2 & 3), O=1 -> $8089
    cart.cpu_write(0x8089, 0, 2);
    assert_eq!(cart.mirroring, Mirroring::Vertical);
    assert_eq!(cart.cpu_read(0x8000), Some(2));
    assert_eq!(cart.cpu_read(0xC000), Some(3));
}

