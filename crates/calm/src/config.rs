//! What is remembered between runs, as a small text file that a person can read. The path of the hand is never in it.

use crate::Settings;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Hindi,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub settings: Settings,
    /// The virtual key code that switches on and off. 0x13 is Pause.
    pub key: u32,
    /// `None` until chosen: then the language of Windows.
    pub language: Option<Language>,
    pub sounds: bool,
    /// Whether second presses that come too soon are ignored.
    pub ignore_second: bool,
    /// Whether the dot has been followed (or setup skipped).
    pub set_up: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            key: 0x13,
            language: None,
            sounds: true,
            ignore_second: true,
            set_up: false,
        }
    }
}

impl Config {
    /// The settings the filter is to use now.
    pub fn filter(&self) -> Settings {
        Settings { bounce_ms: if self.ignore_second { self.settings.bounce_ms } else { 0 }, ..self.settings }
    }

    pub fn write(&self) -> String {
        let s = &self.settings;
        let mut text = String::from("# Calm Pointer. Written by the program; delete this file to start afresh.\n");
        let language = match self.language {
            None => "auto",
            Some(Language::English) => "en",
            Some(Language::Hindi) => "hi",
        };
        // Writing into a String cannot fail.
        let _ = write!(
            text,
            "beat_ms = {:.1}\nsize_px = {:.1}\nlevel = {}\nhold_ms = {}\nbounce_ms = {}\nkey = {}\nlanguage = {}\nsounds = {}\nignore_second = {}\nset_up = {}\n",
            s.beat_ms,
            s.size_px,
            s.level,
            s.hold_ms,
            s.bounce_ms,
            self.key,
            language,
            self.sounds,
            self.ignore_second,
            self.set_up
        );
        text
    }

    /// Reads what it can. Anything missing, unknown or nonsense keeps its usual value: a damaged file must never stop
    /// the program.
    pub fn read(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let number = value.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
            let yes = value.parse::<bool>().ok();
            let s = &mut c.settings;
            match name.trim() {
                "beat_ms" => s.beat_ms = number.map_or(s.beat_ms, |v| v.clamp(70.0, 340.0)),
                "size_px" => s.size_px = number.map_or(s.size_px, |v| v.min(60.0)),
                "level" => s.level = number.map_or(s.level, |v| v.min(f64::from(Settings::MAX_LEVEL)) as u8),
                "hold_ms" => s.hold_ms = number.map_or(s.hold_ms, |v| v.min(5000.0) as u64),
                "bounce_ms" => s.bounce_ms = number.map_or(s.bounce_ms, |v| v.min(500.0) as u64),
                "key" => c.key = value.parse().ok().filter(|k| (1..=254).contains(k)).unwrap_or(c.key),
                "language" => {
                    c.language = match value {
                        "en" => Some(Language::English),
                        "hi" => Some(Language::Hindi),
                        _ => None,
                    }
                }
                "sounds" => c.sounds = yes.unwrap_or(c.sounds),
                "ignore_second" => c.ignore_second = yes.unwrap_or(c.ignore_second),
                "set_up" => c.set_up = yes.unwrap_or(c.set_up),
                _ => {}
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        let c = Config {
            settings: Settings { beat_ms: 142.9, size_px: 17.0, level: 8, hold_ms: 700, bounce_ms: 120 },
            key: 0x91,
            language: Some(Language::Hindi),
            sounds: false,
            ignore_second: false,
            set_up: true,
        };
        assert_eq!(Config::read(&c.write()), c);
    }

    #[test]
    fn a_damaged_file_gives_usual_values() {
        let c = Config::read("\u{feff}level = 99\nbeat_ms = NaN\nkey = 0\nsize_px = -4\njunk\nsounds = perhaps\n");
        assert_eq!(c.settings.level, 10);
        assert_eq!(c.settings.beat_ms, 200.0);
        assert_eq!(c.settings.size_px, 8.0);
        assert_eq!(c.key, 0x13);
        assert!(c.sounds);
        assert_eq!(Config::read(""), Config::default());
    }
}
