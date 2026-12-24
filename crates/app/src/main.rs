//! Calm Pointer: a small program that sits between the mouse and the pointer. No network, no administrator, no driver.
#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod hook;
#[cfg(windows)]
mod store;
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
