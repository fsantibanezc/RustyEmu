use emu_common::Console;
use snes_core::Snes;

fn build_lorom(code: &[u8], reset_addr: u16, nmi_addr: u16) -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000];
    rom[..code.len()].copy_from_slice(code);
    // LoROM header at $7FC0
    rom[0x7FD5] = 0x20; // LoROM
    rom[0x7FDC] = 0xFF;
    rom[0x7FDD] = 0xFF;
    rom[0x7FDE] = 0x00;
    rom[0x7FDF] = 0x00;
    // Native NMI at $7FEA, Emulation Reset at $7FFC
    rom[0x7FEA] = nmi_addr as u8;
    rom[0x7FEB] = (nmi_addr >> 8) as u8;
    rom[0x7FFC] = reset_addr as u8;
    rom[0x7FFD] = (reset_addr >> 8) as u8;
    rom
}

#[test]
fn cpu_65816_native_16bit_and_bcd() {
    // CLC; XCE (enter native mode); REP #$30 (16-bit A/X/Y);
    // LDA #$1234; SED; ADC #$0066 -> $1300 in 16-bit BCD!; STA $0010
    let code = [
        0x18,             // CLC
        0xFB,             // XCE (sets C=1 from old E=1)
        0x18,             // CLC
        0xC2, 0x30,       // REP #$30
        0xA9, 0x34, 0x12, // LDA #$1234
        0xF8,             // SED
        0x69, 0x66, 0x00, // ADC #$0066
        0x8D, 0x10, 0x00, // STA $0010
    ];
    let rom = build_lorom(&code, 0x8000, 0x8000);
    let mut snes = Snes::from_bytes(&rom).unwrap();

    for _ in 0..8 {
        snes.step_instruction();
    }
    assert!(!snes.cpu.e);
    assert_eq!(snes.cpu.a, 0x1300);
    assert_eq!(u16::from_le_bytes([snes.wram[0x10], snes.wram[0x11]]), 0x1300);
}

#[test]
fn smc_copier_header_and_vblank_nmi_audio() {
    // Enable NMI ($4200 = $80), loop forever; NMI handler increments WRAM $0020 and RTI
    let mut code = vec![
        0x18,             // CLC
        0xFB,             // XCE (native mode)
        0xA9, 0x80,       // LDA #$80
        0x8D, 0x00, 0x42, // STA $4200
        0x80, 0xFE,       // BRA -2
    ];
    code.resize(0x20, 0xEA);
    code.extend_from_slice(&[
        0xEE, 0x20, 0x00, // INC $0020
        0x40,             // RTI
    ]);

    let lorom = build_lorom(&code, 0x8000, 0x8020);
    // Prepend 512-byte SMC copier header
    let mut smc = vec![0u8; 512];
    smc.extend_from_slice(&lorom);

    let mut snes = Snes::from_bytes(&smc).unwrap();
    snes.step_frame();
    assert_eq!(snes.wram[0x20], 1, "SNES VBlank NMI should fire once per frame");
    assert_eq!(snes.frame_buffer().len(), 256 * 224);

    let mut audio = Vec::new();
    snes.drain_audio_samples(&mut audio);
    assert!(!audio.is_empty(), "S-DSP should output 44.1 kHz stereo samples");

    // Save state round-trip
    let state = snes.save_state().unwrap();
    snes.wram[0x20] = 0;
    snes.load_state(&state).unwrap();
    assert_eq!(snes.wram[0x20], 1);
}
