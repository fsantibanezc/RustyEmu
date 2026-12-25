use std::collections::HashSet;

use emu_common::JoypadState;
use emu_sdl::draw;
use emu_sdl::input::{keycode_short_name, ControlButton, GamepadInput, InputConfig};
use sdl2::controller::{Button, GameController};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;

pub const UI_W: usize = 960;
pub const UI_H: usize = 720;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindColumn {
    Keyboard = 0,
    Gamepad = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListenState {
    pub player: usize,
    pub row: usize,
    pub col: BindColumn,
}

pub struct ControllerUiState {
    pub active_player: usize,
    pub selected_row: usize,
    pub selected_col: BindColumn,
    pub listening: Option<ListenState>,
    pub status_msg: String,
    pub hover_pos: (i32, i32),
}

impl Default for ControllerUiState {
    fn default() -> Self {
        Self {
            active_player: 0,
            selected_row: 0,
            selected_col: BindColumn::Keyboard,
            listening: None,
            status_msg: String::new(),
            hover_pos: (-1, -1),
        }
    }
}

pub enum ControllerUiAction {
    None,
    BackToHome,
}

impl ControllerUiState {
    fn move_row_up(&mut self) {
        self.selected_row = if self.selected_row == 0 {
            ControlButton::ALL.len() - 1
        } else {
            self.selected_row - 1
        };
    }

    fn move_row_down(&mut self) {
        self.selected_row = (self.selected_row + 1) % ControlButton::ALL.len();
    }

    fn toggle_col(&mut self) {
        self.selected_col = match self.selected_col {
            BindColumn::Keyboard => BindColumn::Gamepad,
            BindColumn::Gamepad => BindColumn::Keyboard,
        };
    }

    fn start_listening(&mut self) {
        self.listening = Some(ListenState {
            player: self.active_player,
            row: self.selected_row,
            col: self.selected_col,
        });
        self.status_msg = match self.selected_col {
            BindColumn::Keyboard => "Press any key (ESC to cancel)...".to_string(),
            BindColumn::Gamepad => {
                "Press any gamepad button or axis (ESC to cancel)...".to_string()
            }
        };
    }

    fn clear_selected_binding(&mut self, config: &mut InputConfig) {
        let btn = ControlButton::ALL[self.selected_row];
        match self.selected_col {
            BindColumn::Keyboard => {
                config.players[self.active_player].keys[self.selected_row] = None;
            }
            BindColumn::Gamepad => {
                config.players[self.active_player].gamepad[self.selected_row] = None;
            }
        }
        let _ = config.save();
        self.status_msg = format!(
            "Cleared P{} {} binding",
            self.active_player + 1,
            btn.short_label()
        );
    }

    pub fn handle_event(
        &mut self,
        event: &Event,
        config: &mut InputConfig,
        controllers: &[GameController],
    ) -> ControllerUiAction {
        // If we are currently listening for a key or gamepad input, capture it first.
        if let Some(listen) = self.listening {
            match event {
                Event::KeyDown {
                    keycode: Some(k),
                    repeat: false,
                    ..
                } => {
                    if *k == Keycode::Escape {
                        self.listening = None;
                        self.status_msg = "Binding cancelled".to_string();
                        return ControllerUiAction::None;
                    }
                    if listen.col == BindColumn::Keyboard {
                        let btn = ControlButton::ALL[listen.row];
                        config.players[listen.player].keys[listen.row] = Some(*k);
                        let _ = config.save();
                        self.listening = None;
                        self.status_msg = format!(
                            "P{} {} -> KEY {}",
                            listen.player + 1,
                            btn.short_label(),
                            keycode_short_name(*k)
                        );
                        return ControllerUiAction::None;
                    }
                }
                Event::ControllerButtonDown { button, .. }
                    if listen.col == BindColumn::Gamepad =>
                {
                    let btn = ControlButton::ALL[listen.row];
                    let gp_in = GamepadInput::Button(*button);
                    config.players[listen.player].gamepad[listen.row] = Some(gp_in);
                    let _ = config.save();
                    self.listening = None;
                    self.status_msg = format!(
                        "P{} {} -> {}",
                        listen.player + 1,
                        btn.short_label(),
                        gp_in.display_name()
                    );
                    return ControllerUiAction::None;
                }
                Event::ControllerAxisMotion { axis, value, .. }
                    if listen.col == BindColumn::Gamepad =>
                {
                    let v = *value as i32;
                    if v.abs() > 16000 {
                        let btn = ControlButton::ALL[listen.row];
                        let gp_in = if v > 0 {
                            GamepadInput::AxisPos(*axis)
                        } else {
                            GamepadInput::AxisNeg(*axis)
                        };
                        config.players[listen.player].gamepad[listen.row] = Some(gp_in);
                        let _ = config.save();
                        self.listening = None;
                        self.status_msg = format!(
                            "P{} {} -> {}",
                            listen.player + 1,
                            btn.short_label(),
                            gp_in.display_name()
                        );
                        return ControllerUiAction::None;
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    self.listening = None;
                    self.status_msg = "Binding cancelled".to_string();
                }
                _ => {}
            }
            return ControllerUiAction::None;
        }

        match event {
            Event::MouseMotion { x, y, .. } => {
                self.hover_pos = (*x, *y);
            }
            Event::KeyDown {
                keycode: Some(k),
                repeat,
                ..
            } => match *k {
                Keycode::Escape if !repeat => return ControllerUiAction::BackToHome,
                Keycode::Up => self.move_row_up(),
                Keycode::Down => self.move_row_down(),
                Keycode::Left | Keycode::Right => self.toggle_col(),
                Keycode::Tab if !repeat => {
                    self.active_player = 1 - self.active_player;
                }
                Keycode::Return if !repeat => self.start_listening(),
                Keycode::Backspace | Keycode::Delete if !repeat => {
                    self.clear_selected_binding(config);
                }
                _ => {}
            },
            Event::ControllerButtonDown { button, .. } => match *button {
                Button::B => return ControllerUiAction::BackToHome,
                Button::DPadUp => self.move_row_up(),
                Button::DPadDown => self.move_row_down(),
                Button::DPadLeft | Button::DPadRight => self.toggle_col(),
                Button::LeftShoulder | Button::RightShoulder => {
                    self.active_player = 1 - self.active_player;
                }
                Button::A => self.start_listening(),
                Button::X => self.clear_selected_binding(config),
                _ => {}
            },
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                let (mx, my) = (*x, *y);
                // Back button
                if (28..=154).contains(&mx) && (20..=56).contains(&my) {
                    return ControllerUiAction::BackToHome;
                }
                // Player tabs
                if (20..=56).contains(&my) {
                    if (660..=788).contains(&mx) {
                        self.active_player = 0;
                        return ControllerUiAction::None;
                    }
                    if (800..=932).contains(&mx) {
                        self.active_player = 1;
                        return ControllerUiAction::None;
                    }
                }
                // Top settings bar
                if (92..=128).contains(&my) {
                    // Gamepad port cycle
                    if (28..=450).contains(&mx) {
                        let p = &mut config.players[self.active_player];
                        let max_port = (controllers.len() as i32) - 1;
                        p.gamepad_port = match p.gamepad_port {
                            -1 => {
                                if max_port >= 0 {
                                    0
                                } else {
                                    -2
                                }
                            }
                            idx if idx >= 0 && idx < max_port => idx + 1,
                            idx if idx >= 0 => -2,
                            _ => -1,
                        };
                        let _ = config.save();
                        self.status_msg = "Updated gamepad port assignment".to_string();
                        return ControllerUiAction::None;
                    }
                    // Left stick as D-Pad toggle
                    if (464..=708).contains(&mx) {
                        let p = &mut config.players[self.active_player];
                        p.left_stick_dpad = !p.left_stick_dpad;
                        let enabled = p.left_stick_dpad;
                        let _ = config.save();
                        self.status_msg = format!(
                            "P{} Left Stick as D-Pad: {}",
                            self.active_player + 1,
                            if enabled { "ON" } else { "OFF" }
                        );
                        return ControllerUiAction::None;
                    }
                    // Deadzone cycle
                    if (720..=932).contains(&mx) {
                        let p = &mut config.players[self.active_player];
                        p.deadzone = match p.deadzone {
                            0..=5500 => 8000,
                            5501..=9500 => 11500,
                            9501..=13500 => 16000,
                            _ => 4900,
                        };
                        let pct = (p.deadzone as i32 * 100) / 32767;
                        let _ = config.save();
                        self.status_msg =
                            format!("P{} Deadzone set to {}%", self.active_player + 1, pct);
                        return ControllerUiAction::None;
                    }
                }

                // Binding table rows (y: 184..616, row_h = 36)
                if (184..616).contains(&my) {
                    let row = ((my - 184) / 36) as usize;
                    if row < ControlButton::ALL.len() {
                        if (220..=378).contains(&mx) {
                            self.selected_row = row;
                            self.selected_col = BindColumn::Keyboard;
                            self.listening = Some(ListenState {
                                player: self.active_player,
                                row,
                                col: BindColumn::Keyboard,
                            });
                            self.status_msg = "Press any key (ESC to cancel)...".to_string();
                            return ControllerUiAction::None;
                        } else if (390..=548).contains(&mx) {
                            self.selected_row = row;
                            self.selected_col = BindColumn::Gamepad;
                            self.listening = Some(ListenState {
                                player: self.active_player,
                                row,
                                col: BindColumn::Gamepad,
                            });
                            self.status_msg =
                                "Press any gamepad button or axis (ESC to cancel)...".to_string();
                            return ControllerUiAction::None;
                        }
                    }
                }

                // Right-side Quick Action buttons
                if (596..=912).contains(&mx) {
                    if (462..=502).contains(&my) {
                        config.players[self.active_player].swap_gamepad_face_buttons();
                        let _ = config.save();
                        self.status_msg = format!(
                            "Swapped P{} Gamepad A/B & X/Y",
                            self.active_player + 1
                        );
                    } else if (516..=556).contains(&my) {
                        config.players[self.active_player] = if self.active_player == 0 {
                            emu_sdl::input::PlayerInputConfig::default_p1()
                        } else {
                            emu_sdl::input::PlayerInputConfig::default_p2()
                        };
                        let _ = config.save();
                        self.status_msg =
                            format!("Reset P{} bindings to defaults", self.active_player + 1);
                    } else if (570..=610).contains(&my) {
                        let _ = config.save();
                        return ControllerUiAction::BackToHome;
                    }
                }
            }
            _ => {}
        }

        ControllerUiAction::None
    }

    pub fn render(
        &self,
        fb: &mut [u32],
        config: &InputConfig,
        controllers: &[GameController],
        keys_down: &HashSet<Keycode>,
    ) {
        fb.fill(0x0F131A);

        // Header
        draw::fill_rect(fb, UI_W, UI_H, 0, 0, UI_W as i32, 76, 0x171D28);
        draw::fill_rect(fb, UI_W, UI_H, 0, 75, UI_W as i32, 1, 0x2A3447);

        let back_hover = (28..=154).contains(&self.hover_pos.0)
            && (20..=56).contains(&self.hover_pos.1);
        draw::fill_rect(
            fb,
            UI_W,
            UI_H,
            28,
            20,
            126,
            36,
            if back_hover { 0x2D3A4F } else { 0x222B3A },
        );
        draw::draw_border(fb, UI_W, UI_H, 28, 20, 126, 36, 0x3B4A62);
        draw::draw_text_centered(fb, UI_W, UI_H, 91, 31, "< BACK", 2, 0xF1F5F9);

        draw::draw_text(fb, UI_W, UI_H, 176, 26, "CONTROLLER SETUP", 3, 0xF1F5F9);

        // Player Tabs
        for (p_idx, (tx, label)) in [(660, "PLAYER 1"), (800, "PLAYER 2")].iter().enumerate() {
            let active = self.active_player == p_idx;
            let bg = if active { 0x3B82F6 } else { 0x222B3A };
            let fg = if active { 0xFFFFFF } else { 0x94A3B8 };
            draw::fill_rect(fb, UI_W, UI_H, *tx, 20, 130, 36, bg);
            draw::draw_border(
                fb,
                UI_W,
                UI_H,
                *tx,
                20,
                130,
                36,
                if active { 0x60A5FA } else { 0x334155 },
            );
            draw::draw_text_centered(fb, UI_W, UI_H, *tx + 65, 31, label, 2, fg);
        }

        let player_cfg = &config.players[self.active_player];

        // Top settings bar
        let port_label = match player_cfg.gamepad_port {
            -2 => "GAMEPAD: DISABLED".to_string(),
            -1 => {
                if let Some(gc) = controllers.get(self.active_player) {
                    let name: String = gc.name().chars().take(18).collect();
                    format!("PORT: AUTO ({})", name)
                } else {
                    "PORT: AUTO (NO GAMEPAD)".to_string()
                }
            }
            idx if idx >= 0 => {
                if let Some(gc) = controllers.get(idx as usize) {
                    let name: String = gc.name().chars().take(18).collect();
                    format!("PORT #{}: {}", idx + 1, name)
                } else {
                    format!("PORT #{}: DISCONNECTED", idx + 1)
                }
            }
            _ => "PORT: AUTO".to_string(),
        };
        draw::fill_rect(fb, UI_W, UI_H, 28, 92, 422, 36, 0x161D2A);
        draw::draw_border(fb, UI_W, UI_H, 28, 92, 422, 36, 0x2A3548);
        draw::draw_text(fb, UI_W, UI_H, 42, 103, &port_label, 2, 0xE2E8F0);

        let stick_label = if player_cfg.left_stick_dpad {
            "L-STICK DPAD: ON"
        } else {
            "L-STICK DPAD: OFF"
        };
        draw::fill_rect(
            fb,
            UI_W,
            UI_H,
            464,
            92,
            244,
            36,
            if player_cfg.left_stick_dpad {
                0x1E3A5F
            } else {
                0x161D2A
            },
        );
        draw::draw_border(
            fb,
            UI_W,
            UI_H,
            464,
            92,
            244,
            36,
            if player_cfg.left_stick_dpad {
                0x3B82F6
            } else {
                0x2A3548
            },
        );
        draw::draw_text_centered(fb, UI_W, UI_H, 586, 103, stick_label, 2, 0xF1F5F9);

        let dz_pct = (player_cfg.deadzone as i32 * 100) / 32767;
        let dz_label = format!("DEADZONE: {}%", dz_pct);
        draw::fill_rect(fb, UI_W, UI_H, 720, 92, 212, 36, 0x161D2A);
        draw::draw_border(fb, UI_W, UI_H, 720, 92, 212, 36, 0x2A3548);
        draw::draw_text_centered(fb, UI_W, UI_H, 826, 103, &dz_label, 2, 0xE2E8F0);

        // Left Panel: Binding Table
        draw::fill_rect(fb, UI_W, UI_H, 28, 148, 532, 488, 0x141A24);
        draw::draw_border(fb, UI_W, UI_H, 28, 148, 532, 488, 0x263042);

        draw::draw_text(fb, UI_W, UI_H, 44, 160, "BUTTON", 2, 0x64748B);
        draw::draw_text_centered(fb, UI_W, UI_H, 299, 160, "KEYBOARD", 2, 0x64748B);
        draw::draw_text_centered(fb, UI_W, UI_H, 469, 160, "GAMEPAD", 2, 0x64748B);
        draw::fill_rect(fb, UI_W, UI_H, 36, 179, 516, 1, 0x263042);

        for (i, btn) in ControlButton::ALL.iter().enumerate() {
            let ry = 184 + (i as i32) * 36;
            let row_sel = i == self.selected_row;
            if row_sel {
                draw::fill_rect(fb, UI_W, UI_H, 34, ry + 1, 520, 34, 0x1C2536);
            }

            draw::draw_text(
                fb,
                UI_W,
                UI_H,
                44,
                ry + 11,
                btn.short_label(),
                2,
                if row_sel { 0xFFFFFF } else { 0xCBD5E1 },
            );

            // Keyboard cell
            let key_listening = self.listening
                == Some(ListenState {
                    player: self.active_player,
                    row: i,
                    col: BindColumn::Keyboard,
                });
            let key_selected = row_sel && self.selected_col == BindColumn::Keyboard;
            let key_bg = if key_listening {
                0x78350F
            } else if key_selected {
                0x1E3A8A
            } else {
                0x1B2230
            };
            let key_border = if key_listening {
                0xF59E0B
            } else if key_selected {
                0x3B82F6
            } else {
                0x2B364A
            };
            draw::fill_rect(fb, UI_W, UI_H, 220, ry + 4, 158, 28, key_bg);
            draw::draw_border(fb, UI_W, UI_H, 220, ry + 4, 158, 28, key_border);

            let key_txt = if key_listening {
                "PRESS KEY...".to_string()
            } else {
                player_cfg.keys[i]
                    .map(keycode_short_name)
                    .unwrap_or_else(|| "---".to_string())
            };
            let key_fg = if key_listening {
                0xFDE68A
            } else if player_cfg.keys[i].is_some() {
                0xF1F5F9
            } else {
                0x64748B
            };
            draw::draw_text_centered(fb, UI_W, UI_H, 299, ry + 11, &key_txt, 2, key_fg);

            // Gamepad cell
            let gp_listening = self.listening
                == Some(ListenState {
                    player: self.active_player,
                    row: i,
                    col: BindColumn::Gamepad,
                });
            let gp_selected = row_sel && self.selected_col == BindColumn::Gamepad;
            let gp_bg = if gp_listening {
                0x78350F
            } else if gp_selected {
                0x1E3A8A
            } else {
                0x1B2230
            };
            let gp_border = if gp_listening {
                0xF59E0B
            } else if gp_selected {
                0x3B82F6
            } else {
                0x2B364A
            };
            draw::fill_rect(fb, UI_W, UI_H, 390, ry + 4, 158, 28, gp_bg);
            draw::draw_border(fb, UI_W, UI_H, 390, ry + 4, 158, 28, gp_border);

            let gp_txt = if gp_listening {
                "PRESS BTN...".to_string()
            } else {
                player_cfg.gamepad[i]
                    .map(|g| g.display_name())
                    .unwrap_or_else(|| "---".to_string())
            };
            let gp_fg = if gp_listening {
                0xFDE68A
            } else if player_cfg.gamepad[i].is_some() {
                0xF1F5F9
            } else {
                0x64748B
            };
            draw::draw_text_centered(fb, UI_W, UI_H, 469, ry + 11, &gp_txt, 2, gp_fg);
        }

        // Right Panel: Live Controller Preview + Quick Actions
        draw::fill_rect(fb, UI_W, UI_H, 576, 148, 356, 488, 0x141A24);
        draw::draw_border(fb, UI_W, UI_H, 576, 148, 356, 488, 0x263042);

        draw::draw_text_centered(fb, UI_W, UI_H, 754, 162, "LIVE INPUT TEST", 2, 0x94A3B8);

        let live_state = if self.listening.is_none() {
            player_cfg.sample(keys_down, controllers, self.active_player)
        } else {
            JoypadState::default()
        };
        draw_controller_diagram(fb, 604, 198, &live_state);

        // Quick Action Buttons
        let actions = [
            (462, "SWAP GP A/B & X/Y", 0x222B3A, 0x3B4A62),
            (516, "RESET TO DEFAULTS", 0x2A1F24, 0x7F1D1D),
            (570, "SAVE & DONE (ESC)", 0x1D4ED8, 0x3B82F6),
        ];
        for (ay, label, bg, border) in actions {
            let hover = (596..=912).contains(&self.hover_pos.0)
                && (ay..=ay + 40).contains(&self.hover_pos.1);
            let final_bg = if hover { bg + 0x0A0A0A } else { bg };
            draw::fill_rect(fb, UI_W, UI_H, 596, ay, 316, 40, final_bg);
            draw::draw_border(fb, UI_W, UI_H, 596, ay, 316, 40, border);
            draw::draw_text_centered(fb, UI_W, UI_H, 754, ay + 13, label, 2, 0xF8FAFC);
        }

        // Status + Footer
        if !self.status_msg.is_empty() {
            draw::draw_text(fb, UI_W, UI_H, 28, 646, &self.status_msg, 2, 0xF59E0B);
        }

        draw::fill_rect(fb, UI_W, UI_H, 0, 676, UI_W as i32, 44, 0x171D28);
        draw::fill_rect(fb, UI_W, UI_H, 0, 676, UI_W as i32, 1, 0x2A3447);
        draw::draw_text_centered(
            fb,
            UI_W,
            UI_H,
            UI_W as i32 / 2,
            692,
            "ARROWS: Navigate  |  ENTER or CLICK: Bind  |  DEL/BACKSPACE: Clear  |  TAB: Switch Player  |  ESC: Back",
            1,
            0x94A3B8,
        );
    }
}

fn draw_controller_diagram(fb: &mut [u32], x: i32, y: i32, state: &JoypadState) {
    // 300 x 196 SNES-inspired controller diagram
    // L and R shoulder buttons
    let l_col = if state.l { 0x38BDF8 } else { 0x334155 };
    let r_col = if state.r { 0x38BDF8 } else { 0x334155 };
    draw::fill_rect(fb, UI_W, UI_H, x + 28, y + 8, 76, 16, l_col);
    draw::draw_border(fb, UI_W, UI_H, x + 28, y + 8, 76, 16, 0x64748B);
    draw::draw_text_centered(fb, UI_W, UI_H, x + 66, y + 12, "L", 1, 0xFFFFFF);

    draw::fill_rect(fb, UI_W, UI_H, x + 196, y + 8, 76, 16, r_col);
    draw::draw_border(fb, UI_W, UI_H, x + 196, y + 8, 76, 16, 0x64748B);
    draw::draw_text_centered(fb, UI_W, UI_H, x + 234, y + 12, "R", 1, 0xFFFFFF);

    // Main controller body
    draw::fill_rect(fb, UI_W, UI_H, x + 12, y + 24, 276, 148, 0x262E3D);
    draw::draw_border(fb, UI_W, UI_H, x + 12, y + 24, 276, 148, 0x475569);

    // D-Pad (centered at x + 66, y + 98)
    let cx = x + 66;
    let cy = y + 98;
    let d_bg = 0x111827;
    draw::fill_rect(fb, UI_W, UI_H, cx - 12, cy - 34, 24, 68, d_bg);
    draw::fill_rect(fb, UI_W, UI_H, cx - 34, cy - 12, 68, 24, d_bg);

    let up_c = if state.up { 0x38BDF8 } else { 0x334155 };
    let dn_c = if state.down { 0x38BDF8 } else { 0x334155 };
    let lf_c = if state.left { 0x38BDF8 } else { 0x334155 };
    let rt_c = if state.right { 0x38BDF8 } else { 0x334155 };

    draw::fill_rect(fb, UI_W, UI_H, cx - 10, cy - 32, 20, 22, up_c);
    draw::fill_rect(fb, UI_W, UI_H, cx - 10, cy + 10, 20, 22, dn_c);
    draw::fill_rect(fb, UI_W, UI_H, cx - 32, cy - 10, 22, 20, lf_c);
    draw::fill_rect(fb, UI_W, UI_H, cx + 10, cy - 10, 22, 20, rt_c);
    draw::fill_rect(fb, UI_W, UI_H, cx - 10, cy - 10, 20, 20, 0x1E293B);

    // Select & Start
    let sel_c = if state.select { 0x38BDF8 } else { 0x475569 };
    let st_c = if state.start { 0x38BDF8 } else { 0x475569 };
    draw::fill_rect(fb, UI_W, UI_H, x + 114, y + 106, 30, 12, sel_c);
    draw::draw_text_centered(fb, UI_W, UI_H, x + 129, y + 124, "SEL", 1, 0x94A3B8);
    draw::fill_rect(fb, UI_W, UI_H, x + 156, y + 106, 30, 12, st_c);
    draw::draw_text_centered(fb, UI_W, UI_H, x + 171, y + 124, "START", 1, 0x94A3B8);

    // Face Buttons (X top, Y left, B bottom, A right)
    let fx = x + 234;
    let fy = y + 98;
    let face = [
        (fx, fy - 28, "X", state.x, 0x3B82F6, 0x1E3A8A),
        (fx - 28, fy, "Y", state.y, 0x22C55E, 0x14532D),
        (fx, fy + 28, "B", state.b, 0xEAB308, 0x713F12),
        (fx + 28, fy, "A", state.a, 0xEF4444, 0x7F1D1D),
    ];
    for (bx, by, lbl, pressed, active_col, idle_col) in face {
        let col = if pressed { active_col } else { idle_col };
        draw::fill_rect(fb, UI_W, UI_H, bx - 12, by - 12, 24, 24, col);
        draw::draw_border(fb, UI_W, UI_H, bx - 12, by - 12, 24, 24, 0xCBD5E1);
        draw::draw_text_centered(fb, UI_W, UI_H, bx, by - 4, lbl, 1, 0xFFFFFF);
    }

    draw::draw_text_centered(
        fb,
        UI_W,
        UI_H,
        x + 150,
        y + 184,
        "PRESS BUTTONS TO TEST MAPPING",
        1,
        0x64748B,
    );
}
