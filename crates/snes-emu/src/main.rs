use std::fs;
use std::process;

use emu_sdl::{run_console, RunConfig};
use snes_core::Snes;

fn main() {
    let config = match RunConfig::from_args("snes-emu") {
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

    let snes = match Snes::from_bytes(&rom) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to load SNES ROM: {e}");
            process::exit(1);
        }
    };

    if let Err(e) = run_console(snes, config) {
        eprintln!("Emulator error: {e}");
        process::exit(1);
    }
}
