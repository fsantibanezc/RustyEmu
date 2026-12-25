use std::fs;
use std::process;

use emu_sdl::{run_console, RunConfig};
use nes_core::Nes;

fn main() {
    let config = match RunConfig::from_args("nes-emu") {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("{msg}");
            process::exit(1);
        }
    };

    let rom = match fs::read(&config.rom_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("Failed to read ROM {}: {e}", config.rom_path.display());
            process::exit(1);
        }
    };

    let nes = match Nes::from_ines(&rom) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("Failed to load NES ROM: {e}");
            process::exit(1);
        }
    };

    if let Err(e) = run_console(nes, config) {
        eprintln!("Emulator error: {e}");
        process::exit(1);
    }
}
