<p align="center">
  <img src="assets/logo_simple_v1_8bit.png" alt="RustyEmu Logo" width="128" />
</p>

<h1 align="center">RustyEmu</h1>

<p align="center">
  Cycle-accurate NTSC NES &amp; SNES emulator and launcher written in Rust with SDL2.
</p>

---

## Screenshots

| Home Launcher | Controller Setup |
| :---: | :---: |
| ![RustyEmu Home Screen](assets/screenshot_home.png) | ![RustyEmu Controller Setup](assets/screenshot_controls.png) |

## Features

- **Cycle-Accurate Cores**:
  - **NES (`nes-core`)**: Ricoh 2A03 CPU, dot-by-dot 341×262 2C02 PPU, 2A03 APU (Pulse 1/2, Triangle, Noise, DMC), and iNES / NES 2.0 mappers (0, 1, 2, 3, 4, 7, 227).
  - **SNES (`snes-core`)**: WDC 65C816 CPU, S-PPU1/2 (Modes 0–7, sprites, color math), S-SMP/S-DSP audio, 8-channel DMA/HDMA, LoROM / HiROM / ExHiROM + SMC header stripping.
- **User-Friendly Launcher (`emu-launcher`)**:
  - Live ROM search (`/`), console & library filters (`ALL`, `FAV`, `RECENT`, `NES`, `SNES`), favorites (`F`), play-time tracking, `[SAV]`/`[ST]` badges, and cover art / save-state thumbnail previews.
- **Interactive Controller Setup**:
  - Rebind **Player 1** and **Player 2** keyboard keys and gamepad buttons/axes, toggle Left Stick as D-Pad, adjust analog deadzone, swap A/B & X/Y face buttons, and test inputs on a live controller diagram.
  - Supports USB/Bluetooth gamepad hot-plugging.
- **Quality-of-Life In-Game Features**:
  - **10 Save State Slots (`0–9`)** with screenshot thumbnails (`F5`/`F7` save/load, `F6`/`F8` cycle slot).
  - **Gameplay Rewind**: Hold `R` to rewind up to ~30 seconds of gameplay.
  - **Display Options**: Toggle `NATIVE`, `4:3 CRT`, and `INTEGER` scaling (`F2`) plus CRT scanlines (`F3`).
  - **Audio & Speed**: Persistent volume & mute (`M`), capped fast-forward (`Tab` at `2X`/`3X`/`4X`/`MAX`), and an `ESC` Pause Menu with on-screen toast notifications.

---

## Installation

### 1. Prerequisites

Install the **Rust toolchain** (`rustup` / `cargo`) and **SDL2 development libraries**:

- **Ubuntu / Debian**:
  ```bash
  sudo apt update
  sudo apt install -y build-essential libsdl2-dev
  ```
- **Fedora**:
  ```bash
  sudo dnf install -y gcc SDL2-devel
  ```
- **Arch Linux**:
  ```bash
  sudo pacman -S --needed base-devel sdl2
  ```

If you don't have Rust installed yet:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Clone & Build

```bash
git clone git@github.com:fsantibanezc/RustyEmu.git
cd RustyEmu
cargo build --release --workspace
```

### Option B: Build & Install `.deb` Package (Debian / Ubuntu)

After cloning the repository and installing the prerequisites above (plus `dpkg-dev` if you want automatic shared-library dependency resolution), build and install the `.deb` package:

```bash
./scripts/build-deb.sh
sudo apt install ./target/rustyemu_0.1.0_amd64.deb
```

This installs `emu-launcher`, `nes-emu`, and `snes-emu` to `/usr/bin/` along with a desktop menu entry and icon. Once installed, you can launch **RustyEmu** from your application menu or run:

```bash
emu-launcher --roms path/to/roms
nes-emu path/to/game.nes --scale 3
snes-emu path/to/game.sfc --scale 3
```

### 3. Add Your ROMs (Not Included)

Place your legally owned ROMs in:
- `roms/nes/` (`.nes`)
- `roms/snes/` (`.sfc`, `.smc`)
- *(Optional)* `roms/covers/<rom_name>.bmp` or `.ppm` for custom cover art

### 4. Run

```bash
# Launch the graphical home screen
./target/release/emu-launcher

# Or run a ROM directly from the CLI
./target/release/nes-emu path/to/game.nes --scale 3
./target/release/snes-emu path/to/game.sfc --scale 3
```

---

## Default Controls & Hotkeys

| Action | Default Keyboard | Gamepad (Default) |
| :--- | :--- | :--- |
| D-Pad | Arrow Keys | D-Pad / Left Stick |
| B / A | `Z` / `X` | `A` / `B` |
| Y / X (SNES) | `A` / `S` | `X` / `Y` |
| L / R (SNES) | `Q` / `W` | `LB` / `RB` |
| Start / Select | `Enter` / `Right Shift` (`Backspace`) | `Start` / `Back` |
| Pause Menu | `Esc` | — |
| Quick Pause / Mute | `Space` / `M` | — |
| Save / Load State | `F5` / `F7` | — |
| Prev / Next Save Slot | `F8` / `F6` | — |
| Rewind / Fast-Forward | `R` (hold) / `Tab` (hold) | — |
| Aspect Ratio / Scanlines | `F2` / `F3` | — |
| Reset / Fullscreen / Home | `F1` / `F11` / `F10` | — |

All controller bindings and settings are saved automatically under `~/.config/retroemu/`.

---

## Architecture

- `crates/emu-common`: Shared `Console` trait, `JoypadState`, and error types.
- `crates/emu-sdl`: Shared SDL2 frontend (display/scanlines, audio scaling, configurable input, save state slots, rewind buffer, OSD & pause menu).
- `crates/emu-launcher`: Graphical ROM browser, library metadata, and interactive controller setup UI.
- `crates/nes-core` & `crates/snes-core`: Cycle-accurate NTSC NES and SNES emulation cores.
- `crates/nes-emu` & `crates/snes-emu`: Standalone CLI binaries.

## License

Distributed under the [MIT License](LICENSE).
