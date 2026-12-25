use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use emu_common::JoypadState;
use sdl2::controller::{Axis, Button, GameController};
use sdl2::keyboard::Keycode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ControlButton {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    B = 4,
    A = 5,
    Y = 6,
    X = 7,
    L = 8,
    R = 9,
    Start = 10,
    Select = 11,
}

impl ControlButton {
    pub const ALL: [ControlButton; 12] = [
        ControlButton::Up,
        ControlButton::Down,
        ControlButton::Left,
        ControlButton::Right,
        ControlButton::B,
        ControlButton::A,
        ControlButton::Y,
        ControlButton::X,
        ControlButton::L,
        ControlButton::R,
        ControlButton::Start,
        ControlButton::Select,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ControlButton::Up => "D-PAD UP",
            ControlButton::Down => "D-PAD DOWN",
            ControlButton::Left => "D-PAD LEFT",
            ControlButton::Right => "D-PAD RIGHT",
            ControlButton::B => "B (NES B / SNES B)",
            ControlButton::A => "A (NES A / SNES A)",
            ControlButton::Y => "Y (SNES)",
            ControlButton::X => "X (SNES)",
            ControlButton::L => "L SHOULDER (SNES)",
            ControlButton::R => "R SHOULDER (SNES)",
            ControlButton::Start => "START",
            ControlButton::Select => "SELECT",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            ControlButton::Up => "UP",
            ControlButton::Down => "DOWN",
            ControlButton::Left => "LEFT",
            ControlButton::Right => "RIGHT",
            ControlButton::B => "B",
            ControlButton::A => "A",
            ControlButton::Y => "Y",
            ControlButton::X => "X",
            ControlButton::L => "L",
            ControlButton::R => "R",
            ControlButton::Start => "START",
            ControlButton::Select => "SELECT",
        }
    }

    fn config_key(self) -> &'static str {
        match self {
            ControlButton::Up => "up",
            ControlButton::Down => "down",
            ControlButton::Left => "left",
            ControlButton::Right => "right",
            ControlButton::B => "b",
            ControlButton::A => "a",
            ControlButton::Y => "y",
            ControlButton::X => "x",
            ControlButton::L => "l",
            ControlButton::R => "r",
            ControlButton::Start => "start",
            ControlButton::Select => "select",
        }
    }

    pub fn set_in_state(self, state: &mut JoypadState, pressed: bool) {
        if !pressed {
            return;
        }
        match self {
            ControlButton::Up => state.up = true,
            ControlButton::Down => state.down = true,
            ControlButton::Left => state.left = true,
            ControlButton::Right => state.right = true,
            ControlButton::B => state.b = true,
            ControlButton::A => state.a = true,
            ControlButton::Y => state.y = true,
            ControlButton::X => state.x = true,
            ControlButton::L => state.l = true,
            ControlButton::R => state.r = true,
            ControlButton::Start => state.start = true,
            ControlButton::Select => state.select = true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadInput {
    Button(Button),
    AxisPos(Axis),
    AxisNeg(Axis),
}

impl GamepadInput {
    pub fn display_name(self) -> String {
        match self {
            GamepadInput::Button(b) => match b {
                Button::A => "BTN A".to_string(),
                Button::B => "BTN B".to_string(),
                Button::X => "BTN X".to_string(),
                Button::Y => "BTN Y".to_string(),
                Button::Back => "BACK".to_string(),
                Button::Guide => "GUIDE".to_string(),
                Button::Start => "START".to_string(),
                Button::LeftStick => "L-STICK BTN".to_string(),
                Button::RightStick => "R-STICK BTN".to_string(),
                Button::LeftShoulder => "LB / L1".to_string(),
                Button::RightShoulder => "RB / R1".to_string(),
                Button::DPadUp => "DPAD UP".to_string(),
                Button::DPadDown => "DPAD DOWN".to_string(),
                Button::DPadLeft => "DPAD LEFT".to_string(),
                Button::DPadRight => "DPAD RIGHT".to_string(),
                other => format!("BTN {:?}", other),
            },
            GamepadInput::AxisPos(a) => format!("{} +", axis_short_name(a)),
            GamepadInput::AxisNeg(a) => format!("{} -", axis_short_name(a)),
        }
    }

    pub fn is_active(self, gc: &GameController, deadzone: i16) -> bool {
        let dz = deadzone as i32;
        match self {
            GamepadInput::Button(b) => gc.button(b),
            GamepadInput::AxisPos(a) => (gc.axis(a) as i32) > dz,
            GamepadInput::AxisNeg(a) => (gc.axis(a) as i32) < -dz,
        }
    }

    fn to_config_str(self) -> String {
        match self {
            GamepadInput::Button(b) => format!("btn:{}", button_to_str(b)),
            GamepadInput::AxisPos(a) => format!("axis+:{}", axis_to_str(a)),
            GamepadInput::AxisNeg(a) => format!("axis-:{}", axis_to_str(a)),
        }
    }

    fn from_config_str(s: &str) -> Option<Self> {
        if let Some(rest) = s.strip_prefix("btn:") {
            str_to_button(rest).map(GamepadInput::Button)
        } else if let Some(rest) = s.strip_prefix("axis+:") {
            str_to_axis(rest).map(GamepadInput::AxisPos)
        } else if let Some(rest) = s.strip_prefix("axis-:") {
            str_to_axis(rest).map(GamepadInput::AxisNeg)
        } else {
            None
        }
    }
}

fn axis_short_name(a: Axis) -> &'static str {
    match a {
        Axis::LeftX => "L-STICK X",
        Axis::LeftY => "L-STICK Y",
        Axis::RightX => "R-STICK X",
        Axis::RightY => "R-STICK Y",
        Axis::TriggerLeft => "LT / L2",
        Axis::TriggerRight => "RT / R2",
    }
}

fn axis_to_str(a: Axis) -> &'static str {
    match a {
        Axis::LeftX => "LeftX",
        Axis::LeftY => "LeftY",
        Axis::RightX => "RightX",
        Axis::RightY => "RightY",
        Axis::TriggerLeft => "TriggerLeft",
        Axis::TriggerRight => "TriggerRight",
    }
}

fn str_to_axis(s: &str) -> Option<Axis> {
    match s {
        "LeftX" => Some(Axis::LeftX),
        "LeftY" => Some(Axis::LeftY),
        "RightX" => Some(Axis::RightX),
        "RightY" => Some(Axis::RightY),
        "TriggerLeft" => Some(Axis::TriggerLeft),
        "TriggerRight" => Some(Axis::TriggerRight),
        _ => None,
    }
}

fn button_to_str(b: Button) -> &'static str {
    match b {
        Button::A => "A",
        Button::B => "B",
        Button::X => "X",
        Button::Y => "Y",
        Button::Back => "Back",
        Button::Guide => "Guide",
        Button::Start => "Start",
        Button::LeftStick => "LeftStick",
        Button::RightStick => "RightStick",
        Button::LeftShoulder => "LeftShoulder",
        Button::RightShoulder => "RightShoulder",
        Button::DPadUp => "DPadUp",
        Button::DPadDown => "DPadDown",
        Button::DPadLeft => "DPadLeft",
        Button::DPadRight => "DPadRight",
        _ => "Unknown",
    }
}

fn str_to_button(s: &str) -> Option<Button> {
    match s {
        "A" => Some(Button::A),
        "B" => Some(Button::B),
        "X" => Some(Button::X),
        "Y" => Some(Button::Y),
        "Back" => Some(Button::Back),
        "Guide" => Some(Button::Guide),
        "Start" => Some(Button::Start),
        "LeftStick" => Some(Button::LeftStick),
        "RightStick" => Some(Button::RightStick),
        "LeftShoulder" => Some(Button::LeftShoulder),
        "RightShoulder" => Some(Button::RightShoulder),
        "DPadUp" => Some(Button::DPadUp),
        "DPadDown" => Some(Button::DPadDown),
        "DPadLeft" => Some(Button::DPadLeft),
        "DPadRight" => Some(Button::DPadRight),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct PlayerInputConfig {
    pub keys: [Option<Keycode>; 12],
    pub gamepad: [Option<GamepadInput>; 12],
    pub left_stick_dpad: bool,
    pub deadzone: i16,
    /// -1 = Auto (P1->0, P2->1), -2 = Disabled, >=0 = specific controller index
    pub gamepad_port: i32,
}

impl PlayerInputConfig {
    pub fn default_p1() -> Self {
        let mut keys = [None; 12];
        keys[ControlButton::Up as usize] = Some(Keycode::Up);
        keys[ControlButton::Down as usize] = Some(Keycode::Down);
        keys[ControlButton::Left as usize] = Some(Keycode::Left);
        keys[ControlButton::Right as usize] = Some(Keycode::Right);
        keys[ControlButton::B as usize] = Some(Keycode::Z);
        keys[ControlButton::A as usize] = Some(Keycode::X);
        keys[ControlButton::Y as usize] = Some(Keycode::A);
        keys[ControlButton::X as usize] = Some(Keycode::S);
        keys[ControlButton::L as usize] = Some(Keycode::Q);
        keys[ControlButton::R as usize] = Some(Keycode::W);
        keys[ControlButton::Start as usize] = Some(Keycode::Return);
        keys[ControlButton::Select as usize] = Some(Keycode::RShift);

        Self {
            keys,
            gamepad: Self::default_gamepad_map(),
            left_stick_dpad: true,
            deadzone: 8000,
            gamepad_port: -1,
        }
    }

    pub fn default_p2() -> Self {
        Self {
            keys: [None; 12],
            gamepad: Self::default_gamepad_map(),
            left_stick_dpad: true,
            deadzone: 8000,
            gamepad_port: -1,
        }
    }

    pub fn default_gamepad_map() -> [Option<GamepadInput>; 12] {
        let mut gp = [None; 12];
        gp[ControlButton::Up as usize] = Some(GamepadInput::Button(Button::DPadUp));
        gp[ControlButton::Down as usize] = Some(GamepadInput::Button(Button::DPadDown));
        gp[ControlButton::Left as usize] = Some(GamepadInput::Button(Button::DPadLeft));
        gp[ControlButton::Right as usize] = Some(GamepadInput::Button(Button::DPadRight));
        gp[ControlButton::B as usize] = Some(GamepadInput::Button(Button::A));
        gp[ControlButton::A as usize] = Some(GamepadInput::Button(Button::B));
        gp[ControlButton::Y as usize] = Some(GamepadInput::Button(Button::X));
        gp[ControlButton::X as usize] = Some(GamepadInput::Button(Button::Y));
        gp[ControlButton::L as usize] = Some(GamepadInput::Button(Button::LeftShoulder));
        gp[ControlButton::R as usize] = Some(GamepadInput::Button(Button::RightShoulder));
        gp[ControlButton::Start as usize] = Some(GamepadInput::Button(Button::Start));
        gp[ControlButton::Select as usize] = Some(GamepadInput::Button(Button::Back));
        gp
    }

    pub fn swap_gamepad_face_buttons(&mut self) {
        self.gamepad.swap(ControlButton::A as usize, ControlButton::B as usize);
        self.gamepad.swap(ControlButton::X as usize, ControlButton::Y as usize);
    }

    pub fn sample(
        &self,
        keys_down: &HashSet<Keycode>,
        controllers: &[GameController],
        player_idx: usize,
    ) -> JoypadState {
        let mut state = JoypadState::default();

        for btn in ControlButton::ALL {
            if let Some(k) = self.keys[btn as usize] {
                if keys_down.contains(&k) {
                    btn.set_in_state(&mut state, true);
                }
            }
        }
        // Keep Backspace as an intuitive secondary Select key for P1 if Select is RShift
        if player_idx == 0
            && self.keys[ControlButton::Select as usize] == Some(Keycode::RShift)
            && keys_down.contains(&Keycode::Backspace)
        {
            state.select = true;
        }

        let gc = match self.gamepad_port {
            -2 => None,
            -1 => controllers.get(player_idx),
            idx if idx >= 0 => controllers.get(idx as usize),
            _ => None,
        };

        if let Some(gc) = gc {
            for btn in ControlButton::ALL {
                if let Some(gp_in) = self.gamepad[btn as usize] {
                    if gp_in.is_active(gc, self.deadzone) {
                        btn.set_in_state(&mut state, true);
                    }
                }
            }
            if self.left_stick_dpad {
                let dz = self.deadzone as i32;
                let lx = gc.axis(Axis::LeftX) as i32;
                let ly = gc.axis(Axis::LeftY) as i32;
                if ly < -dz {
                    state.up = true;
                }
                if ly > dz {
                    state.down = true;
                }
                if lx < -dz {
                    state.left = true;
                }
                if lx > dz {
                    state.right = true;
                }
            }
        }

        state
    }
}

#[derive(Debug, Clone)]
pub struct InputConfig {
    pub players: [PlayerInputConfig; 2],
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            players: [
                PlayerInputConfig::default_p1(),
                PlayerInputConfig::default_p2(),
            ],
        }
    }
}

impl InputConfig {
    pub fn is_key_bound(&self, key: Keycode) -> bool {
        self.players
            .iter()
            .any(|p| p.keys.iter().any(|k| *k == Some(key)))
    }

    pub fn config_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("retroemu").join("controls.cfg");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".config")
                    .join("retroemu")
                    .join("controls.cfg");
            }
        }
        PathBuf::from("controls.cfg")
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let path = Self::config_path();
        let Ok(content) = fs::read_to_string(&path) else {
            return cfg;
        };

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();

            let (p_idx, rest) = if let Some(r) = k.strip_prefix("p1.") {
                (0usize, r)
            } else if let Some(r) = k.strip_prefix("p2.") {
                (1usize, r)
            } else {
                continue;
            };

            let player = &mut cfg.players[p_idx];
            if rest == "left_stick_dpad" {
                if let Ok(b) = v.parse::<bool>() {
                    player.left_stick_dpad = b;
                }
            } else if rest == "deadzone" {
                if let Ok(dz) = v.parse::<i16>() {
                    player.deadzone = dz.clamp(1000, 28000);
                }
            } else if rest == "gamepad_port" {
                if let Ok(port) = v.parse::<i32>() {
                    player.gamepad_port = port;
                }
            } else if let Some(btn_name) = rest.strip_prefix("key.") {
                if let Some(btn) = ControlButton::ALL
                    .iter()
                    .copied()
                    .find(|b| b.config_key() == btn_name)
                {
                    player.keys[btn as usize] = if v == "none" {
                        None
                    } else {
                        Keycode::from_name(v)
                    };
                }
            } else if let Some(btn_name) = rest.strip_prefix("gp.") {
                if let Some(btn) = ControlButton::ALL
                    .iter()
                    .copied()
                    .find(|b| b.config_key() == btn_name)
                {
                    player.gamepad[btn as usize] = if v == "none" {
                        None
                    } else {
                        GamepadInput::from_config_str(v)
                    };
                }
            }
        }

        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let mut out = String::from("# RustyEmu Controller Configuration\n");
        for (idx, p) in self.players.iter().enumerate() {
            let prefix = if idx == 0 { "p1" } else { "p2" };
            out.push_str(&format!("{prefix}.left_stick_dpad = {}\n", p.left_stick_dpad));
            out.push_str(&format!("{prefix}.deadzone = {}\n", p.deadzone));
            out.push_str(&format!("{prefix}.gamepad_port = {}\n", p.gamepad_port));
            for btn in ControlButton::ALL {
                let key_str = match p.keys[btn as usize] {
                    Some(k) => k.name(),
                    None => "none".to_string(),
                };
                out.push_str(&format!("{prefix}.key.{} = {key_str}\n", btn.config_key()));

                let gp_str = match p.gamepad[btn as usize] {
                    Some(g) => g.to_config_str(),
                    None => "none".to_string(),
                };
                out.push_str(&format!("{prefix}.gp.{} = {gp_str}\n", btn.config_key()));
            }
        }

        fs::write(&path, out).map_err(|e| e.to_string())
    }
}

pub fn keycode_short_name(k: Keycode) -> String {
    match k {
        Keycode::Return => "ENTER".to_string(),
        Keycode::RShift => "R-SHIFT".to_string(),
        Keycode::LShift => "L-SHIFT".to_string(),
        Keycode::RCtrl => "R-CTRL".to_string(),
        Keycode::LCtrl => "L-CTRL".to_string(),
        Keycode::Backspace => "BACKSP".to_string(),
        Keycode::Space => "SPACE".to_string(),
        Keycode::Up => "UP".to_string(),
        Keycode::Down => "DOWN".to_string(),
        Keycode::Left => "LEFT".to_string(),
        Keycode::Right => "RIGHT".to_string(),
        _ => k.name().to_uppercase(),
    }
}
