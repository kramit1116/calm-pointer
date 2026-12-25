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
    /// The hold after a click, if someone wrote one into the file. Otherwise the system's double-click time decides.
    pub hold_ms: Option<u64>,
    /// The virtual key code that switches on and off. 0x13 is Pause.
    pub key: u32,
    /// `None` until chosen: then the language of Windows.
    pub language: Option<Language>,
    pub sounds: bool,
    /// Whether second presses that come too soon are ignored.
    pub ignore_second: bool,
    /// The time between the two presses of this person's own double click, if they have shown it: a second press is
    /// never ignored when it comes that late. Kept apart from the measurement, so that following the dot again does not
    /// lose it, and so that it can be forgotten.
    pub double_ms: Option<u64>,
    /// Whether the dot has been followed (or setup skipped).
    pub set_up: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            hold_ms: None,
            key: 0x13,
            language: None,
            sounds: true,
            ignore_second: true,
            double_ms: None,
            set_up: false,
        }
    }
}

impl Config {
    /// The settings the filter is to use now. `double_ms` is the longest the system allows between the two presses of
    /// a double click: the pointer stays that long, and a little more.
    pub fn filter(&self, system_double_ms: u64) -> Settings {
        let settings = self.double_ms.map_or(self.settings, |gap| self.settings.allow_double(gap));
        Settings {
            hold_ms: self.hold_ms.unwrap_or_else(|| (system_double_ms + 100).clamp(500, 5000)),
            bounce_ms: if self.ignore_second { settings.bounce_ms } else { 0 },
            ..settings
        }
    }

    pub fn write(&self) -> String {
        let s = &self.settings;
        let mut text = String::from("# Calm Pointer. Written by the program; delete this file to start afresh.\n");
        let language = match self.language {
            None => "auto",
            Some(Language::English) => "en",
            Some(Language::Hindi) => "hi",
        };
        let hold = self.hold_ms.map_or_else(|| "auto".to_string(), |ms| ms.to_string());
        let double = self.double_ms.map_or_else(|| "none".to_string(), |ms| ms.to_string());
        // Writing into a String cannot fail.
        let _ = write!(
            text,
            "beat_ms = {:.1}\nsize_px = {:.1}\nlevel = {}\nhold_ms = {}\nbounce_ms = {}\nkey = {}\nlanguage = {}\nsounds = {}\nignore_second = {}\ndouble_ms = {}\nset_up = {}\n",
            s.beat_ms,
            s.size_px,
            s.level,
            hold,
            s.bounce_ms,
            self.key,
            language,
            self.sounds,
            self.ignore_second,
            double,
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
                "hold_ms" => c.hold_ms = number.map(|v| v.min(5000.0) as u64),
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
                "double_ms" => c.double_ms = number.map(|v| v.min(1000.0) as u64),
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
            settings: Settings { beat_ms: 142.9, size_px: 17.0, level: 8, bounce_ms: 120, ..Settings::default() },
            hold_ms: Some(700),
            key: 0x91,
            language: Some(Language::Hindi),
            sounds: false,
            ignore_second: false,
            double_ms: Some(140),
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

    #[test]
    fn a_shown_double_click_gets_through_until_it_is_forgotten() {
        let mut c = Config::read("bounce_ms = 120\ndouble_ms = 100");
        assert_eq!(c.filter(500).bounce_ms, 70);
        c.double_ms = None;
        assert_eq!(c.filter(500).bounce_ms, 120);
    }

    #[test]
    fn the_hold_outlasts_the_systems_double_click_unless_set_by_hand() {
        let c = Config::default();
        assert_eq!(c.filter(900).hold_ms, 1000);
        assert_eq!(c.filter(200).hold_ms, 500);
        assert_eq!(Config::read(&c.write()).hold_ms, None);
        assert_eq!(Config::read("hold_ms = 650").filter(900).hold_ms, 650);
    }
}
