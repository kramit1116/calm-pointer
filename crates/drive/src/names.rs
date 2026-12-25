//! `drive --names <process id>`: what Narrator is told of that program's window. Asked of Windows' own
//! accessibility service, which knows a button from a check box without anything being loaded first.

use std::process::ExitCode;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Children, TreeScope_Descendants, UIA_ProcessIdPropertyId,
};

/// The kinds a person presses or slides, by their control type number.
fn pressed(kind: i32) -> Option<&'static str> {
    match kind {
        50000 => Some("Button"),
        50002 => Some("CheckBox"),
        50013 => Some("RadioButton"),
        50015 => Some("Slider"),
        _ => None,
    }
}

/// Toggle, less, slider, more, again, two tick boxes and sounds, two languages, key, close.
const CONTROLS: usize = 12;

fn look(pid: i32) -> windows::core::Result<bool> {
    // SAFETY: plain calls into the accessibility service, on a thread that has started COM.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let by_process = automation.CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(pid))?;
        let window = automation.GetRootElement()?.FindFirst(TreeScope_Children, &by_process)?;
        let all = window.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
        let (mut judged, mut good) = (0, true);
        for i in 0..all.Length()? {
            let element = all.GetElement(i)?;
            let kind = element.CurrentControlType()?.0;
            let id = element.CurrentAutomationId()?.to_string();
            let name = element.CurrentName()?.to_string();
            let r = element.CurrentBoundingRectangle()?;
            let (wide, high) = (r.right - r.left, r.bottom - r.top);
            println!("UIA {kind} id {id} {wide} x {high} {name}");
            // Our own controls are numbered from 100; the rest belong to the window's frame.
            let ours = id.len() == 3 && id.starts_with('1') && id.bytes().all(|b| b.is_ascii_digit());
            let (Some(what), true) = (pressed(kind), ours) else { continue };
            judged += 1;
            if name.trim().is_empty() {
                println!("FAIL Narrator: a {what} has no name");
                good = false;
            }
            if high < 48 {
                println!("FAIL size: '{name}' is {high} px high");
                good = false;
            }
        }
        if judged < CONTROLS {
            println!("FAIL Narrator: only {judged} controls could be told apart");
            good = false;
        }
        if good {
            println!("PASS Narrator: all {judged} controls of the main window have a name and are 48 px or more");
        }
        Ok(good)
    }
}

pub fn run(pid: i32) -> ExitCode {
    match look(pid) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            println!("FAIL Narrator: {e}");
            ExitCode::FAILURE
        }
    }
}
