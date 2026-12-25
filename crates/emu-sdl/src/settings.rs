use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectMode {
    Native,
    FourThree,
    Integer,
}

impl AspectMode {
    pub fn next(self) -> Self {
        match self {
            AspectMode::Native => AspectMode::FourThree,
            AspectMode::FourThree => AspectMode::Integer,
            AspectMode::Integer => AspectMode::Native,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AspectMode::Native => "NATIVE",
            AspectMode::FourThree => "4:3 CRT",
            AspectMode::Integer => "INTEGER",
        }
    }

    fn to_str(self) -> &'static str {
        match self {
            AspectMode::Native => "native",
            AspectMode::FourThree => "4:3",
            AspectMode::Integer => "integer",
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        match s {
            "native" => Some(AspectMode::Native),
            "4:3" => Some(AspectMode::FourThree),
            "integer" => Some(AspectMode::Integer),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppSettings {
    pub aspect_mode: AspectMode,
    pub scanlines: bool,
    pub volume: u8,         // 0..=100
    pub muted: bool,
    pub ff_speed: u8,       // 0 = uncapped, 2 = 2x, 3 = 3x, 4 = 4x
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            aspect_mode: AspectMode::Native,
            scanlines: false,
            volume: 100,
            muted: false,
            ff_speed: 3,
        }
    }
}

impl AppSettings {
    pub fn config_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("retroemu").join("settings.cfg");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".config")
                    .join("retroemu")
                    .join("settings.cfg");
            }
        }
        PathBuf::from("settings.cfg")
    }

    pub fn parse_from_str(content: &str) -> Self {
        let mut s = Self::default();
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "aspect_mode" => {
                    if let Some(m) = AspectMode::from_str(v) {
                        s.aspect_mode = m;
                    }
                }
                "scanlines" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.scanlines = b;
                    }
                }
                "volume" => {
                    if let Ok(vol) = v.parse::<u8>() {
                        s.volume = vol.min(100);
                    }
                }
                "muted" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.muted = b;
                    }
                }
                "ff_speed" => {
                    if let Ok(ff) = v.parse::<u8>() {
                        if matches!(ff, 0 | 2 | 3 | 4) {
                            s.ff_speed = ff;
                        }
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "# RustyEmu Display & Audio Settings\n\
             aspect_mode = {}\n\
             scanlines = {}\n\
             volume = {}\n\
             muted = {}\n\
             ff_speed = {}\n",
            self.aspect_mode.to_str(),
            self.scanlines,
            self.volume,
            self.muted,
            self.ff_speed
        )
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(path) {
            Ok(c) => Self::parse_from_str(&c),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, self.serialize()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip() {
        let orig = AppSettings {
            aspect_mode: AspectMode::FourThree,
            scanlines: true,
            volume: 75,
            muted: true,
            ff_speed: 4,
        };
        let text = orig.serialize();
        let parsed = AppSettings::parse_from_str(&text);
        assert_eq!(parsed.aspect_mode, AspectMode::FourThree);
        assert!(parsed.scanlines);
        assert_eq!(parsed.volume, 75);
        assert!(parsed.muted);
        assert_eq!(parsed.ff_speed, 4);
    }
}
