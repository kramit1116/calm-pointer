//! The settings file, %APPDATA%\calm-pointer\settings.txt.

use calm::Config;
use std::{env, fs, io, path::PathBuf};

fn path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("calm-pointer").join("settings.txt"))
}

pub fn load() -> Config {
    path().and_then(|p| fs::read_to_string(p).ok()).map_or_else(Config::default, |text| Config::read(&text))
}

/// Written beside and then renamed, so that a stop in the middle leaves the old file whole.
#[expect(dead_code, reason = "the window that changes settings is the next milestone")]
pub fn save(config: &Config) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let next = path.with_extension("new");
    fs::write(&next, config.write())?;
    fs::rename(next, path)
}
