//! The thread between the mouse and the pointer. It does arithmetic and moves the pointer, and nothing else: no
//! files, no waiting on locks, no allocation per event.
//!
//! Windows calls a low-level hook on the thread that set it, while that thread waits for messages. If the program ends
//! in any way, the hook ends with it and the mouse is an ordinary mouse.

use calm::{Bounds, Button, Calm, Input, Settings, Verdict};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CancelWaitableTimer, CreateWaitableTimerExW, GetCurrentProcess,
    GetCurrentThread, GetCurrentThreadId, INFINITE, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    SetThreadPriority, SetWaitableTimer, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Messages to the hook thread.
pub const SET_ON: u32 = WM_APP + 1;
pub const SET_SETTINGS: u32 = WM_APP + 2;
pub const STOP: u32 = WM_APP + 3;
/// For the checks: lose the hook silently, as Windows may.
pub const DROP_HOOK: u32 = WM_APP + 4;
/// Posted to the main window when the hook could not be kept.
pub const HOOK_LOST: u32 = WM_APP + 20;

struct State {
    calm: Calm,
    /// What the person chose; the calm itself is also off while we stand aside.
    on: bool,
    aside: bool,
    began: Instant,
    hook: HHOOK,
    heard: Instant,
    unheard_since: Option<Instant>,
    failures: u32,
    main: HWND,
    #[cfg(feature = "test-hooks")]
    times: Times,
}

/// Where the hand alone would have the pointer, for the "Now try" screen to draw. Two numbers in one, so that they are
/// always read together.
static HAND: AtomicU64 = AtomicU64::new(0);

fn tell_hand((x, y): (i32, i32)) {
    HAND.store(u64::from(x as u32) << 32 | u64::from(y as u32), Relaxed);
}

/// As of the mouse's last movement with the calm on.
pub fn hand() -> (i32, i32) {
    let both = HAND.load(Relaxed);
    ((both >> 32) as u32 as i32, both as u32 as i32)
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub struct Hook {
    thread: u32,
    join: Option<JoinHandle<()>>,
}

impl Hook {
    /// Starts the thread. `None` if Windows refused the hook.
    pub fn start(settings: Settings, main: HWND) -> Option<Self> {
        let (ready, is_ready) = mpsc::channel();
        let main = main as usize;
        let join = thread::Builder::new().name("hook".into()).spawn(move || run(settings, main as HWND, ready)).ok()?;
        let thread = is_ready.recv().ok().flatten()?;
        Some(Self { thread, join: Some(join) })
    }

    pub fn post(&self, message: u32, value: WPARAM) {
        // SAFETY: posting a plain number to a thread's queue.
        unsafe { PostThreadMessageW(self.thread, message, value, 0) };
    }

    /// Hands over new settings. The box is taken back by the hook thread.
    pub fn set_settings(&self, settings: Settings) {
        let boxed = Box::into_raw(Box::new(settings));
        // SAFETY: the pointer stays valid until the hook thread takes it back; if posting fails we take it back.
        unsafe {
            if PostThreadMessageW(self.thread, SET_SETTINGS, boxed as WPARAM, 0) == 0 {
                drop(Box::from_raw(boxed));
            }
        }
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        self.post(STOP, 0);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run(settings: Settings, main: HWND, ready: mpsc::Sender<Option<u32>>) {
    // SAFETY: plain calls on this thread; every pointer handed over lives as long as the call.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let mut msg: MSG = std::mem::zeroed();
        // Makes the message queue before anyone posts to it.
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);

        let now = Instant::now();
        let mut calm = Calm::new(settings, cursor(), 0);
        tell_hand(cursor());
        calm.set_bounds(screens());
        let hook = set_hook();
        if hook.is_null() {
            let _ = ready.send(None);
            return;
        }
        STATE.with_borrow_mut(|s| {
            *s = Some(State {
                calm,
                on: true,
                aside: false,
                began: now,
                hook,
                heard: now,
                unheard_since: None,
                failures: 0,
                main,
                #[cfg(feature = "test-hooks")]
                times: Times::default(),
            });
        });
        let listener = listen_to_raw_input();
        let mut timer: HANDLE =
            CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        if timer.is_null() {
            // Before Windows 10 1803 (and on Wine) there is only the coarser one.
            timer = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS);
        }
        let mut ticking = false;
        let _ = ready.send(Some(GetCurrentThreadId()));

        'life: loop {
            // The timer runs only while something is still on its way, so a still mouse costs nothing.
            let wanted = STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.calm.needs_tick()));
            if wanted != ticking {
                ticking = wanted;
                if wanted {
                    let due: i64 = -80_000; // 8 ms from now, in units of 100 ns
                    SetWaitableTimer(timer, &due, 8, None, null(), 0);
                } else {
                    CancelWaitableTimer(timer);
                }
            }
            let woke = MsgWaitForMultipleObjectsEx(1, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if woke == 0 {
                tick();
            }
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                match msg.message {
                    STOP => break 'life,
                    SET_ON => STATE.with_borrow_mut(|s| {
                        if let Some(s) = s {
                            s.on = msg.wParam != 0;
                            let (pointer, now) = (cursor(), s.now());
                            s.calm.set_on(s.on && !s.aside, pointer, now);
                            tell_hand(pointer);
                        }
                    }),
                    SET_SETTINGS => {
                        // SAFETY: made by `Hook::set_settings` with `Box::into_raw`, and posted once.
                        let settings = *Box::from_raw(msg.wParam as *mut Settings);
                        STATE.with_borrow_mut(|s| {
                            if let Some(s) = s {
                                s.calm.set_settings(settings);
                            }
                        });
                    }
                    #[cfg(feature = "test-hooks")]
                    DROP_HOOK => STATE.with_borrow(|s| {
                        if let Some(s) = s {
                            UnhookWindowsHookEx(s.hook);
                        }
                    }),
                    _ => {
                        DispatchMessageW(&msg);
                    }
                }
            }
        }

        STATE.with_borrow_mut(|s| {
            if let Some(s) = s.take() {
                UnhookWindowsHookEx(s.hook);
                #[cfg(feature = "test-hooks")]
                s.times.write();
            }
        });
        if !listener.is_null() {
            DestroyWindow(listener);
        }
    }
}

unsafe fn set_hook() -> HHOOK {
    // SAFETY: `hook_proc` has the signature asked for and lives for the whole program.
    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), GetModuleHandleW(null()), 0) }
}

fn cursor() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: writes one POINT.
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// All the screens together.
fn screens() -> Bounds {
    // SAFETY: reads numbers Windows keeps at hand.
    let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
        .map(|which| unsafe { GetSystemMetrics(which) });
    if w <= 0 || h <= 0 {
        return Bounds::EVERYWHERE;
    }
    Bounds { left: x, top: y, right: x + w - 1, bottom: y + h - 1 }
}

/// A game has hidden the pointer or shut it into a box: it is not ours to move then.
fn not_our_pointer() -> bool {
    // SAFETY: both calls write one structure of the size given.
    unsafe {
        let mut info: CURSORINFO = std::mem::zeroed();
        info.cbSize = size_of::<CURSORINFO>() as u32;
        // Hidden with no handle at all means there is no pointer to speak of, as on a machine nobody sits at.
        if GetCursorInfo(&mut info) != 0 && info.flags == 0 && !info.hCursor.is_null() {
            return true;
        }
        let mut clip = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetClipCursor(&mut clip) == 0 {
            return false;
        }
        let all = screens();
        clip.right - clip.left < (all.right - all.left) / 2 && clip.bottom - clip.top < (all.bottom - all.top) / 2
    }
}

impl State {
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }

    fn place(&mut self, x: i32, y: i32) {
        if cursor() == (x, y) {
            return;
        }
        // SAFETY: moves the pointer.
        unsafe { SetCursorPos(x, y) };
        let got = cursor();
        if got != (x, y) {
            self.calm.corrected(got);
        }
    }

    /// Returns true if the event is to be stopped.
    fn mouse(&mut self, message: u32, data: &MSLLHOOKSTRUCT) -> bool {
        // Movements and clicks made by programs are theirs, and touch and pen are not shaky in this way.
        let injected = data.flags & LLMHF_INJECTED != 0 && !cfg!(feature = "test-hooks");
        let touch_or_pen = data.dwExtraInfo & 0xFFFF_FF00 == 0xFF51_5700;
        if injected || touch_or_pen {
            return false;
        }
        let now = self.now();
        let aside = not_our_pointer();
        if aside != self.aside {
            self.aside = aside;
            self.calm.set_on(self.on && !aside, cursor(), now);
        }
        let button = |b| (b, matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN));
        let (button, down) = match message {
            WM_MOUSEMOVE => {
                if !self.calm.is_on() {
                    return false;
                }
                let pointer = cursor();
                if pointer != self.calm.pointer() {
                    // Something else has moved it: begin again from there.
                    self.calm.reset(pointer, now);
                }
                let (dx, dy) = (data.pt.x - pointer.0, data.pt.y - pointer.1);
                if (dx, dy) == (0, 0) {
                    return false;
                }
                self.calm.set_bounds(screens());
                let verdict = self.calm.event(Input::Move { dx, dy }, now);
                tell_hand(self.calm.hand());
                return match verdict {
                    Verdict::Pass => false,
                    Verdict::Swallow => true,
                    Verdict::Place(x, y) => {
                        self.place(x, y);
                        true
                    }
                };
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => button(Button::Left),
            WM_RBUTTONDOWN | WM_RBUTTONUP => button(Button::Right),
            WM_MBUTTONDOWN | WM_MBUTTONUP => button(Button::Middle),
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                button(if data.mouseData >> 16 == 1 { Button::Back } else { Button::Forward })
            }
            _ => return false,
        };
        let input = if down { Input::Press(button) } else { Input::Release(button) };
        self.calm.event(input, now) == Verdict::Swallow
    }
}

unsafe extern "system" fn hook_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let stop = code == HC_ACTION as i32
        && STATE.with(|cell| {
            // Busy means Windows called us from inside our own moving of the pointer: leave that one alone.
            let Ok(mut state) = cell.try_borrow_mut() else { return false };
            let Some(s) = state.as_mut() else { return false };
            #[cfg(feature = "test-hooks")]
            let start = Instant::now();
            s.heard = Instant::now();
            s.unheard_since = None;
            s.failures = 0;
            // SAFETY: for a low-level mouse hook `l` points to an MSLLHOOKSTRUCT for the length of this call.
            let stop = s.mouse(w as u32, unsafe { &*(l as *const MSLLHOOKSTRUCT) });
            #[cfg(feature = "test-hooks")]
            s.times.add(start.elapsed());
            stop
        });
    if stop {
        return 1;
    }
    // SAFETY: hands the event on as it came.
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

fn tick() {
    STATE.with_borrow_mut(|s| {
        if let Some(s) = s {
            if cursor() != s.calm.pointer() {
                let (pointer, now) = (cursor(), s.now());
                s.calm.reset(pointer, now);
                return;
            }
            let now = s.now();
            if let Verdict::Place(x, y) = s.calm.event(Input::Tick, now) {
                s.place(x, y);
            }
        }
    });
}

/// Windows may silently remove a hook that it finds too slow. Raw input tells us that the mouse still moves: if it
/// does and the hook hears nothing for a second, it is set again.
unsafe fn listen_to_raw_input() -> HWND {
    // SAFETY: a window of a built-in class, never shown, only to receive WM_INPUT.
    unsafe {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if window.is_null() {
            return window;
        }
        SetWindowLongPtrW(window, GWLP_WNDPROC, raw_proc as *const () as isize);
        let mouse = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: window };
        RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32);
        window
    }
}

unsafe extern "system" fn raw_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        // SAFETY: reads this event into a buffer of the size stated.
        let moved = unsafe {
            let mut raw: RAWINPUT = std::mem::zeroed();
            let mut size = size_of::<RAWINPUT>() as u32;
            let header = size_of::<RAWINPUTHEADER>() as u32;
            let got = GetRawInputData(l as _, RID_INPUT, (&raw mut raw).cast(), &mut size, header);
            // Input made by a program has no device behind it.
            let real = !raw.header.hDevice.is_null() || cfg!(feature = "test-hooks");
            got != u32::MAX && real && (raw.data.mouse.lLastX != 0 || raw.data.mouse.lLastY != 0)
        };
        if moved {
            watch();
        }
    }
    // SAFETY: the default handling, which also frees the raw input.
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn watch() {
    STATE.with(|cell| {
        let Ok(mut state) = cell.try_borrow_mut() else { return };
        let Some(s) = state.as_mut() else { return };
        if s.heard.elapsed() < Duration::from_millis(200) {
            return;
        }
        let since = *s.unheard_since.get_or_insert_with(Instant::now);
        if since.elapsed() < Duration::from_secs(1) {
            return;
        }
        s.unheard_since = None;
        // Over a window run as administrator Windows shows the mouse to no one below it. That is not a lost hook,
        // and nothing to tell the person about each time they open Task Manager.
        if in_front_is_above_us() {
            return;
        }
        s.failures += 1;
        // SAFETY: the old handle may already be dead, which unhooking reports and no more.
        unsafe {
            UnhookWindowsHookEx(s.hook);
            s.hook = set_hook();
            if s.hook.is_null() || s.failures == 3 {
                PostMessageW(s.main, HOOK_LOST, 0, 0);
            }
        }
        let (pointer, now) = (cursor(), s.now());
        s.calm.reset(pointer, now);
    });
}

/// Whether the window in front belongs to a program with more rights than ours.
fn in_front_is_above_us() -> bool {
    // SAFETY: handles are closed once asked; every structure is ours and of the size stated.
    unsafe {
        let mut id = 0;
        let front = GetForegroundWindow();
        if front.is_null() || GetWindowThreadProcessId(front, &mut id) == 0 {
            return false;
        }
        // `None`: not even allowed to ask, which only happens looking upwards.
        let elevated = |process: HANDLE| -> Option<bool> {
            let mut token: HANDLE = null_mut();
            if process.is_null() || OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let (mut answer, mut got) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0);
            let size = size_of::<TOKEN_ELEVATION>() as u32;
            let ok = GetTokenInformation(token, TokenElevation, (&raw mut answer).cast(), size, &mut got);
            CloseHandle(token);
            (ok != 0).then_some(answer.TokenIsElevated != 0)
        };
        if elevated(GetCurrentProcess()) == Some(true) {
            return false;
        }
        let theirs = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        let above = elevated(theirs) != Some(false);
        if !theirs.is_null() {
            CloseHandle(theirs);
        }
        above
    }
}

/// How long the hook takes, counted without allocation. Only for the checks.
#[cfg(feature = "test-hooks")]
#[derive(Default)]
struct Times {
    calls: u64,
    under_200_us: u64,
    longest: Duration,
}

#[cfg(feature = "test-hooks")]
impl Times {
    fn add(&mut self, took: Duration) {
        self.calls += 1;
        self.under_200_us += u64::from(took < Duration::from_micros(200));
        self.longest = self.longest.max(took);
    }
    fn write(&self) {
        if let Some(path) = std::env::var_os("CALM_STATS") {
            let text = format!("{} {} {}\n", self.calls, self.under_200_us, self.longest.as_micros());
            let _ = std::fs::write(path, text);
        }
    }
}
