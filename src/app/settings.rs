//! Small persisted preferences (`settings.ini`, plain `key=value` lines).
//!
//! Stored next to the other per-user data: `%APPDATA%\TEXembed` on Windows,
//! `$XDG_CONFIG_HOME/texembed` (or `~/.config/texembed`) elsewhere. Every value
//! is optional and validated on load, so a missing, old or hand-edited file can
//! never stop the app from starting.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Settings {
    pub card_size: Option<f32>,
    pub transparency: Option<bool>,
    pub zoom: Option<f32>,
    pub window_size: Option<[f32; 2]>,
    pub sort: Option<String>,
    pub last_dir: Option<PathBuf>,
}

pub const CARD_SIZE_RANGE: (f32, f32) = (80.0, 260.0);
pub const ZOOM_RANGE: (f32, f32) = (0.5, 3.0);

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "card_size" => {
                    s.card_size = value
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .map(|v| v.clamp(CARD_SIZE_RANGE.0, CARD_SIZE_RANGE.1));
                }
                "transparency" => s.transparency = value.parse().ok(),
                "zoom" => {
                    s.zoom = value
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .map(|v| v.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1));
                }
                "window" => {
                    let mut parts = value.split('x').map(|p| p.trim().parse::<f32>().ok());
                    if let (Some(Some(w)), Some(Some(h)), None) =
                        (parts.next(), parts.next(), parts.next())
                    {
                        if w.is_finite() && h.is_finite() && w >= 400.0 && h >= 300.0 {
                            s.window_size = Some([w.min(10_000.0), h.min(10_000.0)]);
                        }
                    }
                }
                "sort" => s.sort = Some(value.to_string()),
                "last_dir" if !value.is_empty() => s.last_dir = Some(PathBuf::from(value)),
                _ => {}
            }
        }
        s
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        if let Some(v) = self.card_size {
            out += &format!("card_size={v:.0}\n");
        }
        if let Some(v) = self.transparency {
            out += &format!("transparency={v}\n");
        }
        if let Some(v) = self.zoom {
            out += &format!("zoom={v:.2}\n");
        }
        if let Some([w, h]) = self.window_size {
            out += &format!("window={w:.0}x{h:.0}\n");
        }
        if let Some(v) = &self.sort {
            out += &format!("sort={v}\n");
        }
        if let Some(v) = &self.last_dir {
            out += &format!("last_dir={}\n", v.display());
        }
        out
    }

    pub fn path() -> Option<PathBuf> {
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        }?;
        let dir = if cfg!(windows) {
            "TEXembed"
        } else {
            "texembed"
        };
        Some(base.join(dir).join("settings.ini"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    /// Best effort: failing to save preferences must never disturb the user.
    pub fn save(&self) {
        if let Some(path) = Self::path() {
            self.save_to(&path);
        }
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, self.serialize());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_clamps() {
        let s = Settings {
            card_size: Some(150.0),
            transparency: Some(false),
            zoom: Some(1.5),
            window_size: Some([1400.0, 800.0]),
            sort: Some("name".into()),
            last_dir: Some(PathBuf::from("D:/Games/Split Second")),
        };
        assert_eq!(Settings::parse(&s.serialize()), s);
        let bad =
            Settings::parse("card_size=99999\nzoom=nan\nwindow=3x3\ntransparency=maybe\njunk");
        assert_eq!(bad.card_size, Some(CARD_SIZE_RANGE.1));
        assert_eq!(bad.zoom, None);
        assert_eq!(bad.window_size, None);
        assert_eq!(bad.transparency, None);
    }
}
