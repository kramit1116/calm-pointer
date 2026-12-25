use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::Media::timeBeginPeriod;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::GetProcessTimes;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static DOWNS: AtomicI32 = AtomicI32::new(0);
static UPS: AtomicI32 = AtomicI32::new(0);
static AT: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];

const CENTRE: (i32, i32) = (400, 350);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn target_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if matches!(message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
        DOWNS.fetch_add(1, Relaxed);
        AT[0].store(i32::from(l as i16), Relaxed);
        AT[1].store(i32::from((l >> 16) as i16), Relaxed);
    }
    if message == WM_LBUTTONUP {
        UPS.fetch_add(1, Relaxed);
    }
    // SAFETY: the default handling.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// A plain window over the part of the screen used, which counts the clicks it gets.
fn target() -> HWND {
    let (class, title) = (wide("CalmDriveTarget"), wide("click target"));
    // SAFETY: the usual making of a window.
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(target_proc);
        wc.hInstance = GetModuleHandleW(null());
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            WS_EX_TOPMOST,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            800,
            600,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        SetForegroundWindow(window);
        window
    }
}

/// Waits, handling what arrives for our window.
fn wait(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        // SAFETY: an ordinary message loop step.
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
        }
        if Instant::now() >= end {
            return;
        }
        sleep(Duration::from_millis(1));
    }
}

fn pos() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: writes one POINT.
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn mouse(flags: u32, dx: i32, dy: i32) {
    // SAFETY: one INPUT of the size stated.
    unsafe {
        let mut i: INPUT = std::mem::zeroed();
        i.r#type = INPUT_MOUSE;
        i.Anonymous.mi = MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        SendInput(1, &i, size_of::<INPUT>() as i32);
    }
}

fn key(vk: u16) {
    for flags in [0, KEYEVENTF_KEYUP] {
        // SAFETY: one INPUT of the size stated.
        unsafe {
            let mut i: INPUT = std::mem::zeroed();
            i.r#type = INPUT_KEYBOARD;
            i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
            SendInput(1, &i, size_of::<INPUT>() as i32);
        }
        wait(20);
    }
}

/// A hand that shakes at 5 Hz, 8 pixels to each side, sent as a mouse would send it.
struct Hand {
    began: Instant,
    counted: (i32, i32),
}

impl Hand {
    fn new() -> Self {
        Self { began: Instant::now(), counted: (0, 0) }
    }

    /// Shakes for `ms` around where the hand is, and returns where the pointer was every 8 ms.
    fn shake(&mut self, ms: u64) -> Vec<(i32, i32)> {
        let end = Instant::now() + Duration::from_millis(ms);
        let mut seen = vec![];
        while Instant::now() < end {
            let phase = std::f64::consts::TAU * 5.0 * self.began.elapsed().as_secs_f64();
            let to = ((8.0 * phase.sin()).round() as i32, (4.0 * phase.cos()).round() as i32);
            let step = (to.0 - self.counted.0, to.1 - self.counted.1);
            self.counted = to;
            if step != (0, 0) {
                mouse(MOUSEEVENTF_MOVE, step.0, step.1);
            }
            wait(8);
            seen.push(pos());
        }
        seen
    }
}

/// How far the pointer strayed: the sides of the box around the positions.
fn spread(seen: &[(i32, i32)]) -> i32 {
    let side =
        |f: fn(&(i32, i32)) -> i32| seen.iter().map(f).max().unwrap_or(0) - seen.iter().map(f).min().unwrap_or(0);
    side(|p| p.0).max(side(|p| p.1))
}

fn on_wine() -> bool {
    // SAFETY: asks whether a function only Wine has is there.
    unsafe {
        let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_some()
    }
}

struct Report {
    lines: Vec<String>,
    failed: bool,
}

impl Report {
    fn note(&mut self, line: String) {
        println!("{line}");
        self.lines.push(line);
    }
    /// A cost. Wine's figures for these say nothing about Windows, so there they are only written down.
    fn cost(&mut self, ok: bool, what: &str, found: String) {
        if on_wine() {
            self.note(format!("----  {what} (not judged under Wine): {found}"));
        } else {
            self.check(ok, what, found);
        }
    }
    fn check(&mut self, ok: bool, what: &str, found: String) {
        self.failed |= !ok;
        self.note(format!("{} {what}: {found}", if ok { "PASS" } else { "FAIL" }));
    }
}

struct Program {
    child: Child,
    window: HWND,
}

/// Starts the program as it is after setting up: out of sight, in the tray.
fn start(exe: &Path, data: &Path) -> Option<Program> {
    let folder = data.join("calm-pointer");
    fs::create_dir_all(&folder).ok()?;
    fs::write(folder.join("settings.txt"), "set_up = true\n").ok()?;
    launch(exe, data, &["--hidden"])
}

fn launch(exe: &Path, data: &Path, args: &[&str]) -> Option<Program> {
    // The full path: Windows does not look for a bare name where we stand.
    let exe = fs::canonicalize(exe).map_err(|e| println!("cannot find {}: {e}", exe.display())).ok()?;
    let child = Command::new(&exe)
        .args(args)
        .env("APPDATA", data)
        .env("CALM_STATS", data.join("stats"))
        .spawn()
        .map_err(|e| println!("cannot start {}: {e}", exe.display()))
        .ok()?;
    let class = wide("CalmPointerMain");
    for _ in 0..200 {
        wait(50);
        // SAFETY: looks a window up by a name that ends in zero.
        let window = unsafe { FindWindowW(class.as_ptr(), null()) };
        if !window.is_null() {
            wait(500);
            return Some(Program { child, window });
        }
    }
    None
}

impl Program {
    fn post(&self, message: u32) {
        // SAFETY: posting a number to a window.
        unsafe { PostMessageW(self.window, message, 0, 0) };
    }

    /// Processor time used so far.
    fn busy(&self) -> Duration {
        use std::os::windows::io::AsRawHandle;
        let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
        let [created, ended, kernel, user] = &mut t;
        // SAFETY: the handle is the child's, and the four structures are ours.
        unsafe { GetProcessTimes(self.child.as_raw_handle(), created, ended, kernel, user) };
        let hundreds = |f: &FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
        Duration::from_nanos(100 * (hundreds(&t[2]) + hundreds(&t[3])))
    }

    fn quit(mut self) {
        self.post(WM_APP + 24);
        for _ in 0..100 {
            wait(50);
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
        }
        let _ = self.child.kill();
    }
}

fn still(report: &mut Report, hand: &mut Hand, what: &str) {
    hand.shake(1500);
    let seen = hand.shake(2000);
    report.check(spread(&seen) <= 1, what, format!("hand swings 16 px, pointer within {} px", spread(&seen)));
}

fn loose(report: &mut Report, hand: &mut Hand, what: &str) {
    let seen = hand.shake(1500);
    report.check(spread(&seen) >= 14, what, format!("hand swings 16 px, pointer within {} px", spread(&seen)));
}

fn checks(report: &mut Report, exe: &Path, data: &Path, minutes: u64) -> Option<()> {
    let _window = target();
    // SAFETY: places the pointer.
    unsafe { SetCursorPos(CENTRE.0, CENTRE.1) };
    wait(300);

    // Without the program first: the sent movements arrive as sent, or nothing below means anything.
    let before = pos();
    mouse(MOUSEEVENTF_MOVE, 40, 20);
    wait(100);
    let after = pos();
    report.check(
        (after.0 - before.0, after.1 - before.1) == (40, 20),
        "plain mouse",
        format!("{before:?} to {after:?}"),
    );

    let mut program = start(exe, data)?;
    let mut hand = Hand::new();
    still(report, &mut hand, "calmed");

    // The hand comes to the middle of its shaking first, or up to 8 px of that would be counted as travel.
    mouse(MOUSEEVENTF_MOVE, -hand.counted.0, -hand.counted.1);
    wait(500);
    let before = pos();
    for _ in 0..30 {
        mouse(MOUSEEVENTF_MOVE, 10, 0);
        wait(8);
    }
    wait(800);
    let went = pos().0 - before.0;
    report.check((294..=306).contains(&went), "a long movement arrives", format!("sent 300 px, went {went}"));
    hand = Hand::new();
    hand.shake(1500);

    let (downs, ups) = (DOWNS.load(Relaxed), UPS.load(Relaxed));
    let at = pos();
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
    hand.shake(100);
    mouse(MOUSEEVENTF_LEFTUP, 0, 0);
    wait(100);
    let clicked = (DOWNS.load(Relaxed) - downs, UPS.load(Relaxed) - ups, (AT[0].load(Relaxed), AT[1].load(Relaxed)));
    report.check(
        clicked == (1, 1, at),
        "a click arrives where the pointer stands",
        format!("{clicked:?}, pointer {at:?}"),
    );

    wait(700);
    let (downs, ups) = (DOWNS.load(Relaxed), UPS.load(Relaxed));
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
    wait(100);
    mouse(MOUSEEVENTF_LEFTUP, 0, 0);
    wait(20);
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
    wait(20);
    mouse(MOUSEEVENTF_LEFTUP, 0, 0);
    wait(200);
    let got = (DOWNS.load(Relaxed) - downs, UPS.load(Relaxed) - ups);
    report.check(got == (1, 1), "a second press after 20 ms is ignored", format!("{got:?} presses and releases"));

    key(VK_PAUSE);
    wait(200);
    loose(report, &mut hand, "the key switches off");
    key(VK_PAUSE);
    wait(200);
    still(report, &mut hand, "the key switches on");

    program.post(WM_APP + 22);
    wait(200);
    hand.shake(3000);
    still(report, &mut hand, "a hook taken away is put back");

    // At rest, then moving: what it costs.
    wait(1500);
    let used = program.busy();
    wait(10_000);
    let idle = program.busy() - used;
    report.cost(idle < Duration::from_millis(20), "processor while the mouse lies still", format!("{idle:?} in 10 s"));
    let used = program.busy();
    hand.shake(10_000);
    let moving = program.busy() - used;
    report.cost(moving < Duration::from_millis(100), "processor while moving", format!("{moving:?} in 10 s"));

    if minutes > 0 {
        let end = Instant::now() + Duration::from_secs(60 * minutes);
        while Instant::now() < end {
            hand.shake(20_000);
            mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
            hand.shake(100);
            mouse(MOUSEEVENTF_LEFTUP, 0, 0);
            wait(3000);
        }
        still(report, &mut hand, &format!("calmed after {minutes} minutes"));
    }

    program.quit();
    let stats = fs::read_to_string(data.join("stats")).unwrap_or_default();
    let n: Vec<u64> = stats.split_whitespace().filter_map(|v| v.parse().ok()).collect();
    if let [calls, quick, longest] = n[..] {
        report.cost(
            quick * 100 >= calls * 99,
            "time in the hook",
            format!("{quick} of {calls} calls under 0.2 ms, longest {longest} µs"),
        );
    } else {
        report.check(false, "time in the hook", "no timings were written".into());
    }

    // Killed with a button down and in mid-movement.
    // SAFETY: places the pointer.
    unsafe { SetCursorPos(CENTRE.0, CENTRE.1) };
    program = start(exe, data)?;
    hand = Hand::new();
    hand.shake(1000);
    let (downs, ups) = (DOWNS.load(Relaxed), UPS.load(Relaxed));
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
    hand.shake(300);
    mouse(MOUSEEVENTF_MOVE, 30, 0);
    let _ = program.child.kill();
    let _ = program.child.wait();
    wait(300);
    let before = pos();
    mouse(MOUSEEVENTF_MOVE, 40, 20);
    wait(100);
    let after = pos();
    mouse(MOUSEEVENTF_LEFTUP, 0, 0);
    wait(100);
    let moved = (after.0 - before.0, after.1 - before.1);
    let buttons = (DOWNS.load(Relaxed) - downs, UPS.load(Relaxed) - ups);
    report.check(moved == (40, 20), "killed: the next movement is whole", format!("sent (40, 20), went {moved:?}"));
    report.check(buttons == (1, 1), "killed: the button is released", format!("{buttons:?} presses and releases"));
    Some(())
}

/// Sets up from the first start using the keyboard alone, following the dot with a hand that shakes five times a
/// second, and reads what was saved.
fn set_up(report: &mut Report, exe: &Path, data: &Path) -> Option<()> {
    let data = data.join("fresh");
    fs::create_dir_all(&data).ok()?;
    let program = launch(exe, &data, &[])?;
    // SAFETY: questions about the program's window.
    let (scale, mut origin) = unsafe {
        SetForegroundWindow(program.window);
        let mut origin = POINT { x: 0, y: 0 };
        ClientToScreen(program.window, &mut origin);
        (f64::from(GetDpiForWindow(program.window).max(96)) / 96.0, origin)
    };
    // The dot's way, as the program lays it out.
    origin.x += (320.0 * scale) as i32;
    origin.y += (360.0 * scale) as i32;
    wait(500);
    key(VK_RETURN); // Start
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(23) {
        let t = began.elapsed();
        let dot = calm::setup::dot(t.as_millis() as u64);
        let phase = std::f64::consts::TAU * 5.0 * t.as_secs_f64();
        let x = f64::from(origin.x) + dot[0] * 250.0 * scale + 9.0 * phase.sin();
        let y = f64::from(origin.y) + dot[1] * 150.0 * scale + 6.0 * (phase + 1.0).sin();
        let p = pos();
        mouse(MOUSEEVENTF_MOVE, x.round() as i32 - p.0, y.round() as i32 - p.1);
        wait(8);
    }
    wait(500);
    key(VK_RETURN); // Next, after the threads
    wait(300);
    // One, Two, the cross, less, the slider, more, the double click, Back, Next.
    for _ in 0..8 {
        key(VK_TAB);
    }
    key(VK_RETURN);
    wait(300);
    key(VK_RETURN); // Done
    wait(500);
    // The last screen of setting up: the key is tried before it is needed.
    let asked = text_of(program.window, 19);
    key(VK_PAUSE);
    wait(300);
    let off = text_of(program.window, 19);
    key(VK_PAUSE);
    wait(300);
    let on = text_of(program.window, 19);
    report.check(
        asked.contains("Pause") && off.contains("off") && on.contains("your key"),
        "the key is taught by pressing it twice",
        format!("'{asked}', then '{off}', then '{on}'"),
    );
    key(VK_RETURN); // Finish
    wait(300);
    let state = text_of(program.window, 10);
    report.check(state.contains("on"), "setting up ends on the main screen with the calm on", format!("'{state}'"));
    let saved = fs::read_to_string(data.join("calm-pointer").join("settings.txt")).unwrap_or_default();
    let config = calm::Config::read(&saved);
    let s = config.settings;
    report.check(
        config.set_up && (185.0..=215.0).contains(&s.beat_ms) && (4.0..=14.0).contains(&s.size_px) && s.level == 6,
        "set up by keyboard alone; the dot finds a 5 Hz, 9 px shake",
        format!("set up {}, beat {:.0} ms, size {:.1} px, slider {}", config.set_up, s.beat_ms, s.size_px, s.level),
    );
    double_click(report, &program, &data);
    program.quit();
    Some(())
}

/// A press and release of the left button, told to one control as the mouse would tell it.
fn click_on(control: HWND) {
    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        // SAFETY: posting two numbers to a window. The place is inside any control of ours.
        unsafe { PostMessageW(control, message, 0, (10 << 16) | 10) };
        wait(20);
    }
}

/// Follows the dot's screens to "Now try" again and shows a double click there, three times.
fn double_click(report: &mut Report, program: &Program, data: &Path) {
    let click = |id: i32| {
        // SAFETY: looks one of our controls up, and clicks it.
        unsafe { PostMessageW(GetDlgItem(program.window, id), BM_CLICK, 0, 0) };
        wait(300);
    };
    click(102); // Follow the dot again
    click(200); // Start
    wait(23_000);
    // The mouse lay still, so the dot waited: the hand moves until it is done.
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(22) {
        let x = (began.elapsed().as_millis() / 200 % 2) as i32 * 2 - 1;
        mouse(MOUSEEVENTF_MOVE, x * 3, 0);
        wait(16);
    }
    click(202); // Next
    // SAFETY: looks one of our controls up.
    let button = unsafe { GetDlgItem(program.window, 213) };
    click_on(button); // "I double-click"
    wait(1200);
    for _ in 0..3 {
        click_on(button);
        wait(100);
        click_on(button);
        wait(1200);
    }
    let text = text_of(program.window, 213);
    let saved = fs::read_to_string(data.join("calm-pointer").join("settings.txt")).unwrap_or_default();
    let shown = calm::Config::read(&saved).double_ms;
    report.check(
        shown.is_some_and(|ms| (60..=250).contains(&ms)) && text.contains("get through"),
        "three double clicks are learnt",
        format!("{shown:?} ms, '{text}'"),
    );
    click(203); // Back
    click(203); // Back
}

/// The text of one of the program's controls, by its number.
fn text_of(window: HWND, id: i32) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: Windows writes at most as many letters as the buffer holds.
    let n = unsafe { GetDlgItemTextW(window, id, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..n as usize])
}

/// The controls a person must be able to rely on: the key, the slider's ends, and going back without losing anything.
fn controls(report: &mut Report, exe: &Path, data: &Path) -> Option<()> {
    let data = data.join("controls");
    let folder = data.join("calm-pointer");
    fs::create_dir_all(&folder).ok()?;
    let file = folder.join("settings.txt");
    fs::write(&file, "set_up = true\nbeat_ms = 180\nsize_px = 22\nlevel = 9\n").ok()?;
    let saved = || calm::Config::read(&fs::read_to_string(&file).unwrap_or_default());

    // Another program holds the key: started out of sight, ours must still show itself and say so.
    // SAFETY: a key registered for this thread, given back below.
    let held = unsafe { RegisterHotKey(null_mut(), 9, 0, u32::from(VK_PAUSE)) } != 0;
    let program = launch(exe, &data, &["--hidden"])?;
    let window = program.window;
    // SAFETY: questions about the program's window.
    let seen = unsafe { IsWindowVisible(window) } != 0;
    let note = text_of(window, 16);
    report.check(
        held && seen && note.contains("Another program"),
        "a key held elsewhere is said at once",
        format!("window shown {seen}, note '{note}'"),
    );
    // SAFETY: as above.
    unsafe { SetForegroundWindow(window) };
    wait(300);
    key(VK_RETURN); // Done, with no key to have
    wait(300);
    let still_asking = text_of(window, 16);
    report.check(
        still_asking.contains("Another program"),
        "Done does not accept a key we cannot have",
        format!("note '{still_asking}'"),
    );
    key(VK_HOME);
    wait(200);
    report.check(saved().key == u32::from(VK_PAUSE), "Home cannot become the key", format!("key {:#x}", saved().key));
    key(VK_F10);
    wait(200);
    report.check(saved().key == u32::from(VK_F10), "F10 can become the key", format!("key {:#x}", saved().key));
    key(VK_RETURN); // Done
    wait(300);
    let line = text_of(window, 12);
    report.check(line.ends_with("F10"), "the main screen names the key that works", format!("'{line}'"));
    // SAFETY: matches the call above.
    unsafe { UnregisterHotKey(null_mut(), 9) };
    // Choosing without a keyboard shortcut: one of the large buttons.
    // SAFETY: looks our controls up by number.
    let click = |id: i32| unsafe {
        PostMessageW(GetDlgItem(window, id), BM_CLICK, 0, 0);
        wait(300);
    };
    click(107); // Change the key
    click(231); // Scroll Lock
    click(220); // Done
    let line = text_of(window, 12);
    report.check(
        line.ends_with("Scroll Lock") && saved().key == u32::from(VK_SCROLL),
        "a large button chooses the key",
        format!("'{line}'"),
    );
    // SAFETY: puts the keyboard back on the big button, where what follows begins.
    unsafe { SetForegroundWindow(window) };
    wait(300);

    // The focus is on the big button: then less calm, the slider, more calm, follow again.
    for _ in 0..3 {
        key(VK_TAB);
    }
    key(VK_RETURN);
    wait(200);
    report.check(
        saved().settings.level == 10,
        "the + button gives more calm",
        format!("slider {}", saved().settings.level),
    );
    key(VK_TAB);
    key(VK_RETURN); // Follow the dot again
    wait(300);
    key(VK_TAB);
    key(VK_RETURN); // Back
    wait(300);
    let s = saved().settings;
    report.check(
        s.beat_ms == 180.0 && s.size_px == 22.0 && s.level == 10 && !text_of(window, 10).is_empty(),
        "going back from a new setup keeps the old measurement",
        format!("beat {}, size {}, slider {}", s.beat_ms, s.size_px, s.level),
    );
    program.quit();
    Some(())
}

/// The released program must leave movements made by programs alone.
fn shipped(report: &mut Report, exe: &Path, data: &Path) -> Option<()> {
    // SAFETY: places the pointer.
    unsafe { SetCursorPos(CENTRE.0, CENTRE.1) };
    let program = start(exe, data)?;
    let mut hand = Hand::new();
    loose(report, &mut hand, "the released build leaves a program's movements alone");
    program.quit();
    Some(())
}

pub fn run() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(exe) = args.first() else {
        eprintln!("usage: drive calm-pointer.exe [--shipped] [--minutes N] [--out file]");
        return ExitCode::from(2);
    };
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let minutes = option("--minutes").and_then(|v| v.parse().ok()).unwrap_or(0);
    let data: PathBuf = env::temp_dir().join(format!("calm-drive-{}", std::process::id()));
    let _ = fs::create_dir_all(&data);

    // SAFETY: the old settings are read and put back; the values are of the documented shapes.
    let (mut old_mouse, mut old_speed) = ([0i32; 3], 10i32);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        timeBeginPeriod(1);
        // No acceleration while testing, so that what is sent is what a plain mouse would move.
        SystemParametersInfoW(SPI_GETMOUSE, 0, old_mouse.as_mut_ptr().cast(), 0);
        SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&raw mut old_speed).cast(), 0);
        let mut plain = [0i32; 3];
        SystemParametersInfoW(SPI_SETMOUSE, 0, plain.as_mut_ptr().cast(), 0);
        SystemParametersInfoW(SPI_SETMOUSESPEED, 0, 10usize as *mut _, 0);
    }

    let mut report = Report { lines: vec![], failed: false };
    let ran = if args.iter().any(|a| a == "--shipped") {
        shipped(&mut report, Path::new(exe), &data)
    } else {
        set_up(&mut report, Path::new(exe), &data)
            .and_then(|()| controls(&mut report, Path::new(exe), &data))
            .and_then(|()| checks(&mut report, Path::new(exe), &data, minutes))
    };
    if ran.is_none() {
        report.check(false, "the program starts", format!("{exe} showed no window"));
    }

    // SAFETY: as above.
    unsafe {
        SystemParametersInfoW(SPI_SETMOUSE, 0, old_mouse.as_mut_ptr().cast(), 0);
        SystemParametersInfoW(SPI_SETMOUSESPEED, 0, old_speed as usize as *mut _, 0);
    }
    if let Some(out) = option("--out") {
        let _ = fs::write(out, report.lines.join("\n") + "\n");
    }
    let _ = fs::remove_dir_all(&data);
    if report.failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
