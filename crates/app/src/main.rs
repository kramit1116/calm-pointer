//! Calm Pointer: a small program that sits between the mouse and the pointer. No network, no administrator, no driver.
#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod follow;
#[cfg(windows)]
mod hook;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod screens;
#[cfg(all(windows, feature = "test-hooks"))]
mod shots;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod store;
// Also built elsewhere, so that its tests run anywhere.
#[cfg_attr(not(windows), allow(dead_code))]
mod strings;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Calm Pointer is a Windows program. On this system, try: cargo run --release -p sim");
    std::process::exit(1);
}
