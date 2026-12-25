mod controller_ui;
mod library;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use controller_ui::{ControllerUiAction, ControllerUiState, UI_H, UI_W};
use emu_sdl::draw;
use emu_sdl::input::{keycode_short_name, ControlButton, InputConfig};
use emu_sdl::savestate;
use emu_sdl::settings::AppSettings;
use emu_sdl::{open_controllers, refresh_controllers, run_session, ExitAction};
use library::{format_play_time, load_cover_art, LibraryMeta};
use nes_core::Nes;
use sdl2::audio::AudioSpecDesired;
use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use sdl2::pixels::PixelFormatEnum;
use snes_core::Snes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConsoleKind {
    Nes,
    Snes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterTab {
    All,
    Fav,
    Recent,
    Nes,
    Snes,
}

impl FilterTab {
    fn prev(self) -> Self {
        match self {
            FilterTab::All => FilterTab::Snes,
            FilterTab::Fav => FilterTab::All,
            FilterTab::Recent => FilterTab::Fav,
            FilterTab::Nes => FilterTab::Recent,
            FilterTab::Snes => FilterTab::Nes,
        }
    }

    fn next(self) -> Self {
        match self {
            FilterTab::All => FilterTab::Fav,
            FilterTab::Fav => FilterTab::Recent,
            FilterTab::Recent => FilterTab::Nes,
            FilterTab::Nes => FilterTab::Snes,
            FilterTab::Snes => FilterTab::All,
        }
    }
}

fn move_selection_up(selected: &mut usize, len: usize) {
    if len > 0 {
        *selected = if *selected == 0 { len - 1 } else { *selected - 1 };
    }
}

fn move_selection_down(selected: &mut usize, len: usize) {
    if len > 0 {
        *selected = (*selected + 1) % len;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    ControllerSetup,
}

#[derive(Debug, Clone)]
struct RomEntry {
    key: String,
    name: String,
    kind: ConsoleKind,
    path: PathBuf,
    size_kb: u64,
    has_sav: bool,
    has_state: bool,
    cover_art: Option<Vec<u32>>,
}

fn scan_roms(roms_root: &Path) -> Vec<RomEntry> {
    let mut list = Vec::new();
    let dirs = [
        (roms_root.join("nes"), ConsoleKind::Nes, &["nes"][..]),
        (roms_root.join("snes"), ConsoleKind::Snes, &["sfc", "smc"][..]),
    ];

    for (dir, kind, exts) in dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_lowercase())
                        .unwrap_or_default();
                    if exts.contains(&ext.as_str()) {
                        let name = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Unknown")
                            .to_string();
                        let key = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&name)
                            .to_string();
                        let size_kb = entry.metadata().map(|m| m.len() / 1024).unwrap_or(0);
                        let has_sav = path.with_extension("sav").exists();
                        let has_state = savestate::any_slot_exists(&path);
                        let cover_art = load_cover_art(
                            roms_root,
                            &name,
                            savestate::THUMB_W,
                            savestate::THUMB_H,
                        );
                        list.push(RomEntry {
                            key,
                            name,
                            kind,
                            path,
                            size_kb,
                            has_sav,
                            has_state,
                            cover_art,
                        });
                    }
                }
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

fn find_roms_root() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--roms" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        }
    }
    let cwd_roms = PathBuf::from("roms");
    if cwd_roms.is_dir() {
        return cwd_roms;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("roms"))
        .unwrap_or(cwd_roms)
}

fn wrap_text(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(current);
            if lines.len() >= max_lines {
                return lines;
            }
            current = word.to_string();
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    lines
}

fn format_size(kb: u64) -> String {
    if kb >= 1024 {
        format!("{:.1} MB", kb as f64 / 1024.0)
    } else {
        format!("{} KB", kb)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_home_screen(
    fb: &mut [u32],
    tab: FilterTab,
    all_roms: &[RomEntry],
    filtered: &[usize],
    selected: usize,
    scroll: usize,
    search_query: &str,
    search_active: bool,
    status_msg: &str,
    controllers: &[GameController],
    input_config: &InputConfig,
    library: &LibraryMeta,
    hover_pos: (i32, i32),
) {
    const MAX_ROWS: usize = 11;
    const ROW_H: i32 = 42;
    const LIST_Y: i32 = 148;

    fb.fill(0x0F131A);

    // Header bar
    draw::fill_rect(fb, UI_W, UI_H, 0, 0, UI_W as i32, 76, 0x171D28);
    draw::fill_rect(fb, UI_W, UI_H, 0, 75, UI_W as i32, 1, 0x2A3447);
    draw::draw_text(fb, UI_W, UI_H, 28, 16, "RUSTYEMU", 3, 0xF1F5F9);
    draw::draw_text(fb, UI_W, UI_H, 28, 46, "CYCLE-ACCURATE NES & SNES", 1, 0x64748B);

    // Header action buttons (44px tall: y=16..60)
    let ctrl_hover = (476..=676).contains(&hover_pos.0) && (16..=60).contains(&hover_pos.1);
    let ctrl_bg = if ctrl_hover { 0x2563EB } else { 0x1E3A5F };
    draw::fill_rect(fb, UI_W, UI_H, 476, 16, 200, 44, ctrl_bg);
    draw::draw_border(fb, UI_W, UI_H, 476, 16, 200, 44, 0x3B82F6);
    let gp_dot_col = if controllers.is_empty() {
        0x64748B
    } else {
        0x22C55E
    };
    draw::fill_rect(fb, UI_W, UI_H, 490, 24, 8, 8, gp_dot_col);
    draw::draw_text_centered(fb, UI_W, UI_H, 580, 21, "CONTROLS", 2, 0xF8FAFC);
    let ctrl_sub = if controllers.is_empty() {
        "(C)  NO GAMEPAD".to_string()
    } else {
        format!("(C)  {} GAMEPAD(S)", controllers.len())
    };
    draw::draw_text_centered(fb, UI_W, UI_H, 576, 43, &ctrl_sub, 1, 0xBFDBFE);

    let ref_hover = (686..=794).contains(&hover_pos.0) && (16..=60).contains(&hover_pos.1);
    draw::fill_rect(
        fb,
        UI_W,
        UI_H,
        686,
        16,
        108,
        44,
        if ref_hover { 0x2D3A4F } else { 0x222B3A },
    );
    draw::draw_border(fb, UI_W, UI_H, 686, 16, 108, 44, 0x334155);
    draw::draw_text_centered(fb, UI_W, UI_H, 740, 21, "REFRESH", 2, 0xF1F5F9);
    draw::draw_text_centered(fb, UI_W, UI_H, 740, 43, "(F5)", 1, 0x94A3B8);

    let fs_hover = (804..=932).contains(&hover_pos.0) && (16..=60).contains(&hover_pos.1);
    draw::fill_rect(
        fb,
        UI_W,
        UI_H,
        804,
        16,
        128,
        44,
        if fs_hover { 0x2D3A4F } else { 0x222B3A },
    );
    draw::draw_border(fb, UI_W, UI_H, 804, 16, 128, 44, 0x334155);
    draw::draw_text_centered(fb, UI_W, UI_H, 868, 21, "FULLSCREEN", 2, 0xF1F5F9);
    draw::draw_text_centered(fb, UI_W, UI_H, 868, 43, "(F11)", 1, 0x94A3B8);

    // Search Bar
    let search_bg = if search_active { 0x1A2232 } else { 0x141A24 };
    let search_border = if search_active { 0x3B82F6 } else { 0x263042 };
    draw::fill_rect(fb, UI_W, UI_H, 28, 90, 342, 34, search_bg);
    draw::draw_border(fb, UI_W, UI_H, 28, 90, 342, 34, search_border);
    if search_query.is_empty() && !search_active {
        draw::draw_text(
            fb,
            UI_W,
            UI_H,
            40,
            100,
            "/ SEARCH ROMS...",
            2,
            0x64748B,
        );
    } else {
        let shown: String = search_query.chars().take(22).collect();
        let prompt = if search_active {
            format!("SEARCH: {}_", shown)
        } else {
            format!("SEARCH: {}", shown)
        };
        draw::draw_text(fb, UI_W, UI_H, 40, 100, &prompt, 2, 0xF1F5F9);
        if !search_query.is_empty() {
            draw::fill_rect(fb, UI_W, UI_H, 340, 95, 24, 24, 0x2A3447);
            draw::draw_text_centered(fb, UI_W, UI_H, 352, 100, "X", 2, 0xCBD5E1);
        }
    }

    // Filter Tabs with counts
    let total_cnt = all_roms.len();
    let fav_cnt = all_roms
        .iter()
        .filter(|r| library.get(&r.key).favorite)
        .count();
    let nes_cnt = all_roms
        .iter()
        .filter(|r| r.kind == ConsoleKind::Nes)
        .count();
    let snes_cnt = all_roms
        .iter()
        .filter(|r| r.kind == ConsoleKind::Snes)
        .count();

    let tabs = [
        (FilterTab::All, format!("ALL({total_cnt})"), 382, 100),
        (FilterTab::Fav, format!("FAV({fav_cnt})"), 490, 100),
        (FilterTab::Recent, "RECENT".to_string(), 598, 106),
        (FilterTab::Nes, format!("NES({nes_cnt})"), 712, 102),
        (FilterTab::Snes, format!("SNES({snes_cnt})"), 822, 110),
    ];
    for (t, label, tx, tw) in tabs {
        let active = t == tab;
        let bg = if active {
            match t {
                FilterTab::All => 0x3B82F6,
                FilterTab::Fav => 0xD97706,
                FilterTab::Recent => 0x0D9488,
                FilterTab::Nes => 0xEF4444,
                FilterTab::Snes => 0x8B5CF6,
            }
        } else {
            0x222B3A
        };
        let fg = if active { 0xFFFFFF } else { 0x94A3B8 };
        draw::fill_rect(fb, UI_W, UI_H, tx, 90, tw, 34, bg);
        draw::draw_text_centered(fb, UI_W, UI_H, tx + tw / 2, 100, &label, 2, fg);
    }

    // Left Panel: ROM List
    draw::fill_rect(fb, UI_W, UI_H, 28, 138, 612, 484, 0x141A24);
    draw::draw_border(fb, UI_W, UI_H, 28, 138, 612, 484, 0x263042);

    if filtered.is_empty() {
        draw::draw_text_centered(
            fb,
            UI_W,
            UI_H,
            334,
            360,
            "NO MATCHING ROMS FOUND",
            2,
            0x64748B,
        );
        draw::draw_text_centered(
            fb,
            UI_W,
            UI_H,
            334,
            386,
            "Place .nes in roms/nes or .sfc/.smc in roms/snes",
            1,
            0x475569,
        );
    } else {
        for (i, &rom_idx) in filtered.iter().skip(scroll).take(MAX_ROWS).enumerate() {
            let rom = &all_roms[rom_idx];
            let idx = scroll + i;
            let ry = LIST_Y + (i as i32) * ROW_H;
            let is_sel = idx == selected;
            let is_hover = (36..=620).contains(&hover_pos.0)
                && (ry..ry + 38).contains(&hover_pos.1);

            if is_sel {
                draw::fill_rect(fb, UI_W, UI_H, 36, ry, 584, 38, 0x243045);
                draw::draw_border(fb, UI_W, UI_H, 36, ry, 584, 38, 0x3B82F6);
            } else if is_hover {
                draw::fill_rect(fb, UI_W, UI_H, 36, ry, 584, 38, 0x1A2232);
            }

            let (badge_txt, badge_col) = match rom.kind {
                ConsoleKind::Nes => ("NES", 0xEF4444),
                ConsoleKind::Snes => ("SNES", 0x8B5CF6),
            };
            draw::fill_rect(fb, UI_W, UI_H, 46, ry + 8, 56, 22, badge_col);
            draw::draw_text_centered(fb, UI_W, UI_H, 74, ry + 12, badge_txt, 2, 0xFFFFFF);

            let meta = library.get(&rom.key);
            if meta.favorite {
                draw::draw_text(fb, UI_W, UI_H, 108, ry + 12, "*", 2, 0xFBBF24);
            }

            let name_x = if meta.favorite { 124 } else { 114 };
            let max_name_chars = if rom.has_sav || rom.has_state { 24 } else { 30 };
            let mut display_name: String = rom.name.chars().take(max_name_chars).collect();
            if rom.name.chars().count() > max_name_chars {
                display_name.push_str("..");
            }
            let text_col = if is_sel { 0xFFFFFF } else { 0xCBD5E1 };
            draw::draw_text(fb, UI_W, UI_H, name_x, ry + 12, &display_name, 2, text_col);

            // Save / State badges
            let mut badge_x = 534;
            if rom.has_state {
                badge_x -= 36;
                draw::fill_rect(fb, UI_W, UI_H, badge_x, ry + 10, 32, 18, 0x78350F);
                draw::draw_text_centered(fb, UI_W, UI_H, badge_x + 16, ry + 15, "ST", 1, 0xFDE68A);
            }
            if rom.has_sav {
                badge_x -= 40;
                draw::fill_rect(fb, UI_W, UI_H, badge_x, ry + 10, 36, 18, 0x064E3B);
                draw::draw_text_centered(fb, UI_W, UI_H, badge_x + 18, ry + 15, "SAV", 1, 0x6EE7B7);
            }

            let sz = format_size(rom.size_kb);
            draw::draw_text(fb, UI_W, UI_H, 540, ry + 12, &sz, 2, 0x64748B);
        }

        // Scrollbar
        if filtered.len() > MAX_ROWS {
            let track_y = LIST_Y;
            let track_h = (MAX_ROWS as i32) * ROW_H - 4;
            draw::fill_rect(fb, UI_W, UI_H, 626, track_y, 6, track_h, 0x1E293B);
            let thumb_h = ((MAX_ROWS as f32 / filtered.len() as f32) * track_h as f32)
                .max(24.0) as i32;
            let max_scroll = filtered.len() - MAX_ROWS;
            let thumb_y = track_y
                + ((scroll as f32 / max_scroll as f32) * (track_h - thumb_h) as f32) as i32;
            draw::fill_rect(fb, UI_W, UI_H, 626, thumb_y, 6, thumb_h, 0x3B82F6);
        }
    }

    // Right Panel: Game Details & Quick Controls
    draw::fill_rect(fb, UI_W, UI_H, 654, 138, 278, 484, 0x141A24);
    draw::draw_border(fb, UI_W, UI_H, 654, 138, 278, 484, 0x263042);

    if let Some(&rom_idx) = filtered.get(selected) {
        let rom = &all_roms[rom_idx];
        let meta = library.get(&rom.key);
        draw::draw_text(fb, UI_W, UI_H, 670, 154, "SELECTED GAME", 2, 0x64748B);

        // Favorite toggle pill in Selected Game header
        let fav_hover = (846..=916).contains(&hover_pos.0) && (148..=170).contains(&hover_pos.1);
        let fav_bg = if meta.favorite {
            0xB45309
        } else if fav_hover {
            0x2D3A4F
        } else {
            0x222B3A
        };
        draw::fill_rect(fb, UI_W, UI_H, 846, 148, 70, 22, fav_bg);
        draw::draw_border(
            fb,
            UI_W,
            UI_H,
            846,
            148,
            70,
            22,
            if meta.favorite { 0xFBBF24 } else { 0x334155 },
        );
        draw::draw_text_centered(
            fb,
            UI_W,
            UI_H,
            881,
            155,
            if meta.favorite { "* FAV" } else { "FAV (F)" },
            1,
            if meta.favorite { 0xFEF3C7 } else { 0x94A3B8 },
        );

        draw::fill_rect(fb, UI_W, UI_H, 670, 174, 246, 1, 0x263042);

        let lines = wrap_text(&rom.name, 20, 3);
        for (li, line) in lines.iter().enumerate() {
            draw::draw_text(
                fb,
                UI_W,
                UI_H,
                670,
                186 + (li as i32) * 20,
                line,
                2,
                0xF1F5F9,
            );
        }

        let sys_str = match rom.kind {
            ConsoleKind::Nes => "SYSTEM: NES",
            ConsoleKind::Snes => "SYSTEM: SNES",
        };
        draw::draw_text(fb, UI_W, UI_H, 670, 250, sys_str, 1, 0x94A3B8);
        draw::draw_text(
            fb,
            UI_W,
            UI_H,
            670,
            264,
            &format!("SIZE: {}", format_size(rom.size_kb)),
            1,
            0x94A3B8,
        );
        draw::draw_text(
            fb,
            UI_W,
            UI_H,
            670,
            278,
            &format!("PLAYED: {}", format_play_time(meta.play_seconds)),
            1,
            0x94A3B8,
        );
        draw::draw_text(
            fb,
            UI_W,
            UI_H,
            670,
            292,
            &format!(
                "SRAM: {}  STATE: {}",
                if rom.has_sav { "YES" } else { "NO" },
                if rom.has_state { "YES" } else { "NO" }
            ),
            1,
            0x94A3B8,
        );

        let play_hover = (670..=916).contains(&hover_pos.0) && (312..=352).contains(&hover_pos.1);
        draw::fill_rect(
            fb,
            UI_W,
            UI_H,
            670,
            312,
            246,
            40,
            if play_hover { 0x16A34A } else { 0x15803D },
        );
        draw::draw_border(fb, UI_W, UI_H, 670, 312, 246, 40, 0x22C55E);
        draw::draw_text_centered(fb, UI_W, UI_H, 793, 325, "PLAY (ENTER)", 2, 0xFFFFFF);

        // Cover art or save state thumbnail preview
        let preview_img = rom.cover_art.as_deref().or_else(|| None);
        let fallback_thumb = if preview_img.is_none() {
            savestate::first_occupied_slot(&rom.path)
                .and_then(|slot| savestate::load_thumbnail(&rom.path, slot))
        } else {
            None
        };
        if let Some(thumb) = preview_img.or(fallback_thumb.as_deref()) {
            let tx = 852;
            let ty = 248;
            draw::draw_border(
                fb,
                UI_W,
                UI_H,
                tx - 1,
                ty - 1,
                savestate::THUMB_W as i32 + 2,
                savestate::THUMB_H as i32 + 2,
                0x3B82F6,
            );
            for py in 0..savestate::THUMB_H {
                let row_start = (ty as usize + py) * UI_W + tx as usize;
                let src_start = py * savestate::THUMB_W;
                fb[row_start..row_start + savestate::THUMB_W]
                    .copy_from_slice(&thumb[src_start..src_start + savestate::THUMB_W]);
            }
        }
    } else {
        draw::draw_text_centered(fb, UI_W, UI_H, 793, 240, "NO GAME SELECTED", 2, 0x475569);
    }

    // P1 Controls Summary
    draw::draw_text(fb, UI_W, UI_H, 670, 376, "P1 INPUT SUMMARY", 2, 0x64748B);
    draw::fill_rect(fb, UI_W, UI_H, 670, 396, 246, 1, 0x263042);

    let gp_status = if let Some(gc) = controllers.first() {
        let n: String = gc.name().chars().take(26).collect();
        format!("PAD: {}", n)
    } else {
        "PAD: NONE (KEYBOARD)".to_string()
    };
    draw::draw_text(fb, UI_W, UI_H, 670, 408, &gp_status, 1, 0x38BDF8);

    let p1 = &input_config.players[0];
    let k_name = |b: ControlButton| {
        p1.keys[b as usize]
            .map(keycode_short_name)
            .unwrap_or_else(|| "-".to_string())
    };
    let summary_lines = [
        format!(
            "D-PAD: {}/{}/{}/{}",
            k_name(ControlButton::Up),
            k_name(ControlButton::Down),
            k_name(ControlButton::Left),
            k_name(ControlButton::Right)
        ),
        format!(
            "B/A: {} / {}   Y/X: {} / {}",
            k_name(ControlButton::B),
            k_name(ControlButton::A),
            k_name(ControlButton::Y),
            k_name(ControlButton::X)
        ),
        format!(
            "L/R: {} / {}   START: {}",
            k_name(ControlButton::L),
            k_name(ControlButton::R),
            k_name(ControlButton::Start)
        ),
        "ESC: Pause | R: Rewind".to_string(),
        "F5/F7: Save/Load | F6/F8: Slot".to_string(),
        "SPACE: Pause | TAB: Fast-Fwd".to_string(),
    ];
    for (i, line) in summary_lines.iter().enumerate() {
        draw::draw_text(
            fb,
            UI_W,
            UI_H,
            670,
            428 + (i as i32) * 16,
            line,
            1,
            0x94A3B8,
        );
    }

    let setup_hover = (670..=916).contains(&hover_pos.0) && (568..=604).contains(&hover_pos.1);
    draw::fill_rect(
        fb,
        UI_W,
        UI_H,
        670,
        568,
        246,
        36,
        if setup_hover { 0x2D3A4F } else { 0x222B3A },
    );
    draw::draw_border(fb, UI_W, UI_H, 670, 568, 246, 36, 0x3B82F6);
    draw::draw_text_centered(fb, UI_W, UI_H, 793, 579, "SETUP CONTROLLERS", 2, 0xE2E8F0);

    // Status line
    if !status_msg.is_empty() {
        draw::draw_text(fb, UI_W, UI_H, 28, 636, status_msg, 2, 0xF59E0B);
    }

    // Footer
    draw::fill_rect(fb, UI_W, UI_H, 0, 676, UI_W as i32, 44, 0x171D28);
    draw::fill_rect(fb, UI_W, UI_H, 0, 676, UI_W as i32, 1, 0x2A3447);
    draw::draw_text_centered(
        fb,
        UI_W,
        UI_H,
        UI_W as i32 / 2,
        692,
        "UP/DOWN or D-PAD: Browse  |  /: Search  |  ENTER or A: Launch  |  C or X: Controls  |  ESC: Quit",
        1,
        0x94A3B8,
    );
}

fn dump_ui_screenshots(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let sample_roms = vec![
        RomEntry {
            key: "dkc.sfc".into(),
            name: "Donkey Kong Country (USA)".into(),
            kind: ConsoleKind::Snes,
            path: PathBuf::from("dkc.sfc"),
            size_kb: 4096,
            has_sav: true,
            has_state: true,
            cover_art: None,
        },
        RomEntry {
            key: "zelda.sfc".into(),
            name: "Legend of Zelda - A Link to the Past".into(),
            kind: ConsoleKind::Snes,
            path: PathBuf::from("zelda.sfc"),
            size_kb: 1024,
            has_sav: true,
            has_state: false,
            cover_art: None,
        },
        RomEntry {
            key: "smw.sfc".into(),
            name: "Super Mario World (USA)".into(),
            kind: ConsoleKind::Snes,
            path: PathBuf::from("smw.sfc"),
            size_kb: 512,
            has_sav: true,
            has_state: true,
            cover_art: None,
        },
        RomEntry {
            key: "smb3.nes".into(),
            name: "Super Mario Bros. 3 (USA)".into(),
            kind: ConsoleKind::Nes,
            path: PathBuf::from("smb3.nes"),
            size_kb: 384,
            has_sav: false,
            has_state: true,
            cover_art: None,
        },
        RomEntry {
            key: "yoshi.smc".into(),
            name: "Super Mario World 2 - Yoshi's Island".into(),
            kind: ConsoleKind::Snes,
            path: PathBuf::from("yoshi.smc"),
            size_kb: 2048,
            has_sav: true,
            has_state: false,
            cover_art: None,
        },
    ];
    let filtered: Vec<usize> = (0..sample_roms.len()).collect();
    let input_config = InputConfig::default();
    let mut library = LibraryMeta::default();
    library.entries.insert(
        "zelda.sfc".into(),
        library::RomMeta {
            favorite: true,
            play_seconds: 3920,
            last_played: 1,
        },
    );
    let mut fb = vec![0u32; UI_W * UI_H];

    render_home_screen(
        &mut fb,
        FilterTab::All,
        &sample_roms,
        &filtered,
        1,
        0,
        "",
        false,
        "",
        &[],
        &input_config,
        &library,
        (-1, -1),
    );
    write_ppm(&out_dir.join("home.ppm"), UI_W, UI_H, &fb)?;

    let ctrl_ui = ControllerUiState::default();
    let mut keys_down = HashSet::new();
    keys_down.insert(Keycode::X);
    keys_down.insert(Keycode::Right);
    ctrl_ui.render(&mut fb, &input_config, &[], &keys_down);
    write_ppm(&out_dir.join("controls.ppm"), UI_W, UI_H, &fb)?;
    Ok(())
}

fn write_ppm(path: &Path, w: usize, h: usize, fb: &[u32]) -> Result<(), String> {
    let mut bytes = format!("P6\n{w} {h}\n255\n").into_bytes();
    bytes.reserve(w * h * 3);
    for &px in fb {
        bytes.push(((px >> 16) & 0xFF) as u8);
        bytes.push(((px >> 8) & 0xFF) as u8);
        bytes.push((px & 0xFF) as u8);
    }
    fs::write(path, bytes).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--dump-screenshots" {
            let dir = args
                .next()
                .ok_or_else(|| "--dump-screenshots requires a directory".to_string())?;
            return dump_ui_screenshots(Path::new(&dir));
        }
    }
    let roms_root = find_roms_root();
    let mut roms = scan_roms(&roms_root);

    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "0");
    let sdl = sdl2::init().map_err(|e| e.to_string())?;
    let video = sdl.video().map_err(|e| e.to_string())?;
    let window = video
        .window("RustyEmu - NES & SNES Home", UI_W as u32, UI_H as u32)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .accelerated()
        .build()
        .map_err(|e| e.to_string())?;

    let audio = sdl.audio().map_err(|e| e.to_string())?;
    let desired = AudioSpecDesired {
        freq: Some(44_100),
        channels: Some(2),
        samples: Some(1024),
    };
    let audio_queue = audio
        .open_queue::<i16, _>(None, &desired)
        .map_err(|e| e.to_string())?;
    audio_queue.resume();

    let gc_sub = sdl.game_controller().ok();
    let mut controllers = open_controllers(gc_sub.as_ref());
    let mut input_config = InputConfig::load();
    let mut settings = AppSettings::load();
    let mut library = LibraryMeta::load();
    let mut event_pump = sdl.event_pump().map_err(|e| e.to_string())?;

    let mut fb = vec![0u32; UI_W * UI_H];
    let mut screen = Screen::Home;
    let mut tab = FilterTab::All;
    let mut selected = 0usize;
    let mut scroll = 0usize;
    let mut search_query = String::new();
    let mut search_active = false;
    let mut is_fullscreen = false;
    let mut status_msg = String::new();
    let mut hover_pos = (-1i32, -1i32);
    let mut ctrl_ui = ControllerUiState::default();
    let mut keys_down: HashSet<Keycode> = HashSet::new();
    let mut stick_x: i8 = 0;
    let mut stick_y: i8 = 0;

    'launcher: loop {
        canvas
            .window_mut()
            .set_title("RustyEmu - NES & SNES Home")
            .ok();
        let _ = canvas.set_integer_scale(false);
        canvas
            .set_logical_size(UI_W as u32, UI_H as u32)
            .map_err(|e| e.to_string())?;
        let texture_creator = canvas.texture_creator();
        let mut texture = texture_creator
            .create_texture_streaming(PixelFormatEnum::ARGB8888, UI_W as u32, UI_H as u32)
            .map_err(|e| e.to_string())?;

        audio_queue.pause();
        let launch_rom: Option<RomEntry>;

        'menu: loop {
            let mut refresh = false;
            let q_lower = search_query.to_ascii_lowercase();
            let mut filtered: Vec<usize> = roms
                .iter()
                .enumerate()
                .filter(|(_, r)| match tab {
                    FilterTab::All => true,
                    FilterTab::Fav => library.get(&r.key).favorite,
                    FilterTab::Recent => library.get(&r.key).last_played > 0,
                    FilterTab::Nes => r.kind == ConsoleKind::Nes,
                    FilterTab::Snes => r.kind == ConsoleKind::Snes,
                })
                .filter(|(_, r)| q_lower.is_empty() || r.name.to_ascii_lowercase().contains(&q_lower))
                .map(|(i, _)| i)
                .collect();
            if tab == FilterTab::Recent {
                filtered.sort_by(|&a, &b| {
                    library
                        .get(&roms[b].key)
                        .last_played
                        .cmp(&library.get(&roms[a].key).last_played)
                });
            }

            if !filtered.is_empty() && selected >= filtered.len() {
                selected = filtered.len() - 1;
            }
            if selected < scroll {
                scroll = selected;
            } else if selected >= scroll + 11 {
                scroll = selected - 10;
            }

            for event in event_pump.poll_iter() {
                match &event {
                    Event::Quit { .. } => break 'launcher,
                    Event::ControllerDeviceAdded { .. } => {
                        refresh_controllers(gc_sub.as_ref(), &mut controllers);
                        status_msg = format!("Controller connected ({} active)", controllers.len());
                    }
                    Event::ControllerDeviceRemoved { .. } => {
                        refresh_controllers(gc_sub.as_ref(), &mut controllers);
                        status_msg = format!("Controller removed ({} active)", controllers.len());
                    }
                    Event::KeyDown {
                        keycode: Some(k), ..
                    } => {
                        keys_down.insert(*k);
                    }
                    Event::KeyUp {
                        keycode: Some(k), ..
                    } => {
                        keys_down.remove(k);
                    }
                    _ => {}
                }

                if screen == Screen::ControllerSetup {
                    match ctrl_ui.handle_event(&event, &mut input_config, &controllers) {
                        ControllerUiAction::BackToHome => {
                            screen = Screen::Home;
                        }
                        ControllerUiAction::None => {}
                    }
                    continue;
                }

                // Home Screen event handling
                match event {
                    Event::MouseMotion { x, y, .. } => {
                        hover_pos = (x, y);
                    }
                    Event::MouseWheel { y, .. } => {
                        if !filtered.is_empty() {
                            if y > 0 {
                                scroll = scroll.saturating_sub(2);
                            } else if y < 0 {
                                let max_scroll = filtered.len().saturating_sub(11);
                                scroll = (scroll + 2).min(max_scroll);
                            }
                            if selected < scroll {
                                selected = scroll;
                            } else if selected >= scroll + 11 {
                                selected = (scroll + 10).min(filtered.len() - 1);
                            }
                        }
                    }
                    Event::TextInput { text, .. } if search_active => {
                        for ch in text.chars() {
                            if ch.is_ascii_graphic() || ch == ' ' {
                                search_query.push(ch);
                                selected = 0;
                                scroll = 0;
                            }
                        }
                    }
                    Event::KeyDown {
                        keycode: Some(k),
                        repeat,
                        ..
                    } => {
                        if search_active {
                            match k {
                                Keycode::Escape => {
                                    search_active = false;
                                    search_query.clear();
                                    selected = 0;
                                    scroll = 0;
                                }
                                Keycode::Return => {
                                    search_active = false;
                                }
                                Keycode::Backspace => {
                                    search_query.pop();
                                    selected = 0;
                                    scroll = 0;
                                }
                                Keycode::Up => move_selection_up(&mut selected, filtered.len()),
                                Keycode::Down => move_selection_down(&mut selected, filtered.len()),
                                _ => {}
                            }
                        } else {
                            match k {
                                Keycode::Escape if !repeat => break 'launcher,
                                Keycode::Slash if !repeat => {
                                    search_active = true;
                                }
                                Keycode::C if !repeat => {
                                    ctrl_ui.listening = None;
                                    ctrl_ui.status_msg.clear();
                                    screen = Screen::ControllerSetup;
                                }
                                Keycode::F if !repeat => {
                                    if let Some(&rom_idx) = filtered.get(selected) {
                                        let fav = library.toggle_favorite(&roms[rom_idx].key);
                                        status_msg = if fav {
                                            format!("Added '{}' to Favorites", roms[rom_idx].name)
                                        } else {
                                            format!("Removed '{}' from Favorites", roms[rom_idx].name)
                                        };
                                    }
                                }
                                Keycode::Up => move_selection_up(&mut selected, filtered.len()),
                                Keycode::Down => move_selection_down(&mut selected, filtered.len()),
                                Keycode::PageUp if !filtered.is_empty() => {
                                    selected = selected.saturating_sub(11);
                                }
                                Keycode::PageDown if !filtered.is_empty() => {
                                    selected = (selected + 11).min(filtered.len() - 1);
                                }
                                Keycode::Left => {
                                    tab = tab.prev();
                                    selected = 0;
                                    scroll = 0;
                                }
                                Keycode::Right => {
                                    tab = tab.next();
                                    selected = 0;
                                    scroll = 0;
                                }
                                Keycode::Return if !repeat => {
                                    if let Some(&rom_idx) = filtered.get(selected) {
                                        launch_rom = Some(roms[rom_idx].clone());
                                        break 'menu;
                                    }
                                }
                                Keycode::F5 if !repeat => {
                                    refresh = true;
                                }
                                Keycode::F11 if !repeat => {
                                    is_fullscreen = !is_fullscreen;
                                    let mode = if is_fullscreen {
                                        sdl2::video::FullscreenType::Desktop
                                    } else {
                                        sdl2::video::FullscreenType::Off
                                    };
                                    let _ = canvas.window_mut().set_fullscreen(mode);
                                }
                                _ => {}
                            }
                        }
                    }
                    Event::MouseButtonDown {
                        mouse_btn: MouseButton::Left,
                        x,
                        y,
                        clicks,
                        ..
                    } => {
                        // Header buttons
                        if (16..=60).contains(&y) {
                            if (476..=676).contains(&x) {
                                search_active = false;
                                ctrl_ui.listening = None;
                                ctrl_ui.status_msg.clear();
                                screen = Screen::ControllerSetup;
                                continue;
                            } else if (686..=794).contains(&x) {
                                refresh = true;
                                continue;
                            } else if (804..=932).contains(&x) {
                                is_fullscreen = !is_fullscreen;
                                let mode = if is_fullscreen {
                                    sdl2::video::FullscreenType::Desktop
                                } else {
                                    sdl2::video::FullscreenType::Off
                                };
                                let _ = canvas.window_mut().set_fullscreen(mode);
                                continue;
                            }
                        }

                        // Search bar & clear button
                        if (90..=124).contains(&y) && (28..=370).contains(&x) {
                            if !search_query.is_empty() && (340..=364).contains(&x) {
                                search_query.clear();
                                selected = 0;
                                scroll = 0;
                            } else {
                                search_active = true;
                            }
                            continue;
                        } else {
                            search_active = false;
                        }

                        // Filter tabs
                        if (90..=124).contains(&y) {
                            if (382..=482).contains(&x) {
                                tab = FilterTab::All;
                                selected = 0;
                                scroll = 0;
                            } else if (490..=590).contains(&x) {
                                tab = FilterTab::Fav;
                                selected = 0;
                                scroll = 0;
                            } else if (598..=704).contains(&x) {
                                tab = FilterTab::Recent;
                                selected = 0;
                                scroll = 0;
                            } else if (712..=814).contains(&x) {
                                tab = FilterTab::Nes;
                                selected = 0;
                                scroll = 0;
                            } else if (822..=932).contains(&x) {
                                tab = FilterTab::Snes;
                                selected = 0;
                                scroll = 0;
                            }
                        } else if (846..=916).contains(&x) && (148..=170).contains(&y) {
                            if let Some(&rom_idx) = filtered.get(selected) {
                                let fav = library.toggle_favorite(&roms[rom_idx].key);
                                status_msg = if fav {
                                    format!("Added '{}' to Favorites", roms[rom_idx].name)
                                } else {
                                    format!("Removed '{}' from Favorites", roms[rom_idx].name)
                                };
                            }
                        } else if (148..610).contains(&y) && (36..=620).contains(&x) {
                            let row = ((y - 148) / 42) as usize;
                            let idx = scroll + row;
                            if idx < filtered.len() {
                                if clicks >= 2 || idx == selected {
                                    launch_rom = Some(roms[filtered[idx]].clone());
                                    break 'menu;
                                }
                                selected = idx;
                            }
                        } else if (670..=916).contains(&x) && (312..=352).contains(&y) {
                            if let Some(&rom_idx) = filtered.get(selected) {
                                launch_rom = Some(roms[rom_idx].clone());
                                break 'menu;
                            }
                        } else if (670..=916).contains(&x) && (568..=604).contains(&y) {
                            ctrl_ui.listening = None;
                            ctrl_ui.status_msg.clear();
                            screen = Screen::ControllerSetup;
                        }
                    }
                    Event::ControllerButtonDown { button, .. } => match button {
                        Button::DPadUp => move_selection_up(&mut selected, filtered.len()),
                        Button::DPadDown => move_selection_down(&mut selected, filtered.len()),
                        Button::DPadLeft | Button::LeftShoulder => {
                            search_active = false;
                            tab = tab.prev();
                            selected = 0;
                            scroll = 0;
                        }
                        Button::DPadRight | Button::RightShoulder => {
                            search_active = false;
                            tab = tab.next();
                            selected = 0;
                            scroll = 0;
                        }
                        Button::A | Button::Start => {
                            if let Some(&rom_idx) = filtered.get(selected) {
                                launch_rom = Some(roms[rom_idx].clone());
                                break 'menu;
                            }
                        }
                        Button::Y => {
                            if let Some(&rom_idx) = filtered.get(selected) {
                                let fav = library.toggle_favorite(&roms[rom_idx].key);
                                status_msg = if fav {
                                    format!("Added '{}' to Favorites", roms[rom_idx].name)
                                } else {
                                    format!("Removed '{}' from Favorites", roms[rom_idx].name)
                                };
                            }
                        }
                        Button::X | Button::Back => {
                            search_active = false;
                            ctrl_ui.listening = None;
                            ctrl_ui.status_msg.clear();
                            screen = Screen::ControllerSetup;
                        }
                        Button::B if search_active => {
                            search_active = false;
                        }
                        _ => {}
                    },
                    Event::ControllerAxisMotion { axis, value, .. } => {
                        let v = i32::from(value);
                        const TRIG: i32 = 16_000;
                        const RESET: i32 = 8_000;
                        match axis {
                            Axis::LeftY => {
                                if v < -TRIG && stick_y != -1 {
                                    stick_y = -1;
                                    move_selection_up(&mut selected, filtered.len());
                                } else if v > TRIG && stick_y != 1 {
                                    stick_y = 1;
                                    move_selection_down(&mut selected, filtered.len());
                                } else if v.abs() < RESET {
                                    stick_y = 0;
                                }
                            }
                            Axis::LeftX => {
                                if v < -TRIG && stick_x != -1 {
                                    stick_x = -1;
                                    search_active = false;
                                    tab = tab.prev();
                                    selected = 0;
                                    scroll = 0;
                                } else if v > TRIG && stick_x != 1 {
                                    stick_x = 1;
                                    search_active = false;
                                    tab = tab.next();
                                    selected = 0;
                                    scroll = 0;
                                } else if v.abs() < RESET {
                                    stick_x = 0;
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }

            if refresh {
                roms = scan_roms(&roms_root);
                status_msg = format!("Refreshed: {} ROM(s)", roms.len());
                continue 'menu;
            }

            match screen {
                Screen::Home => render_home_screen(
                    &mut fb,
                    tab,
                    &roms,
                    &filtered,
                    selected,
                    scroll,
                    &search_query,
                    search_active,
                    &status_msg,
                    &controllers,
                    &input_config,
                    &library,
                    hover_pos,
                ),
                Screen::ControllerSetup => {
                    ctrl_ui.render(&mut fb, &input_config, &controllers, &keys_down);
                }
            }

            texture
                .with_lock(None, |dst: &mut [u8], pitch: usize| {
                    let row_bytes = UI_W * 4;
                    for y in 0..UI_H {
                        let src_row = &fb[y * UI_W..(y + 1) * UI_W];
                        let dst_row = &mut dst[y * pitch..y * pitch + row_bytes];
                        let src_bytes = unsafe {
                            std::slice::from_raw_parts(src_row.as_ptr() as *const u8, row_bytes)
                        };
                        dst_row.copy_from_slice(src_bytes);
                    }
                })
                .map_err(|e| e.to_string())?;

            canvas.clear();
            let _ = canvas.copy(&texture, None, None);
            canvas.present();
            std::thread::sleep(Duration::from_millis(16));
        }

        if let Some(entry) = launch_rom {
            status_msg.clear();
            let started_at = Instant::now();
            match fs::read(&entry.path) {
                Ok(bytes) => {
                    let res = match entry.kind {
                        ConsoleKind::Nes => Nes::from_ines(&bytes)
                            .map_err(|e| e.to_string())
                            .and_then(|nes| {
                                run_session(
                                    nes,
                                    &entry.path,
                                    &mut canvas,
                                    &mut event_pump,
                                    Some(&audio_queue),
                                    gc_sub.as_ref(),
                                    &mut controllers,
                                    &mut input_config,
                                    &mut settings,
                                    &mut is_fullscreen,
                                    true,
                                )
                            }),
                        ConsoleKind::Snes => Snes::from_bytes(&bytes)
                            .map_err(|e| e.to_string())
                            .and_then(|snes| {
                                run_session(
                                    snes,
                                    &entry.path,
                                    &mut canvas,
                                    &mut event_pump,
                                    Some(&audio_queue),
                                    gc_sub.as_ref(),
                                    &mut controllers,
                                    &mut input_config,
                                    &mut settings,
                                    &mut is_fullscreen,
                                    true,
                                )
                            }),
                    };
                    let elapsed = started_at.elapsed().as_secs();
                    library.record_session(&entry.key, elapsed);
                    // Rescan ROMs on return so [SAV] / [ST] badges reflect any newly created saves
                    roms = scan_roms(&roms_root);
                    keys_down.clear();
                    match res {
                        Ok(ExitAction::Quit) => break 'launcher,
                        Ok(ExitAction::ReturnToMenu) => {}
                        Err(e) => status_msg = format!("Error: {e}"),
                    }
                }
                Err(e) => status_msg = format!("Read error: {e}"),
            }
        }
    }

    Ok(())
}
