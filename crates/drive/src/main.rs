//! `drive calm-pointer.exe [--minutes N]`: starts the program (built with `test-hooks`) and checks it with real input.
//! It moves the mouse of the machine it runs on: meant for a test machine.

#[cfg(windows)]
mod names;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--names") {
        return match args.next().and_then(|v| v.parse().ok()) {
            Some(pid) => names::run(pid),
            None => std::process::ExitCode::from(2),
        };
    }
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("A Windows program; see crates/drive/wine.sh.");
    std::process::exit(2);
}
