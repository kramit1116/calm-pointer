//! `drive calm-pointer.exe [--minutes N]`: starts the program (built with `test-hooks`) and checks it with real input.
//! It moves the mouse of the machine it runs on: meant for a test machine.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("A Windows program; see crates/drive/wine.sh.");
    std::process::exit(2);
}
