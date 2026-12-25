//! Every word on screen, in both languages. `{}` is filled in by the program.

use calm::Language;

pub struct Words {
    pub title: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub switch_on: &'static str,
    pub switch_off: &'static str,
    pub how_calm: &'static str,
    pub level: &'static str,
    pub follow_again: &'static str,
    pub ignore_second: &'static str,
    pub start_with_windows: &'static str,
    pub sounds: &'static str,
    pub language: &'static str,
    pub key_is: &'static str,
    pub change_key: &'static str,
    pub quit: &'static str,
    pub promise: &'static str,
    pub see_title: &'static str,
    pub see_help: &'static str,
    pub start: &'static str,
    pub skip: &'static str,
    pub follow_title: &'static str,
    pub follow_help: &'static str,
    pub seconds_left: &'static str,
    pub thread_title: &'static str,
    pub thread_legend: &'static str,
    pub steady: &'static str,
    pub details: &'static str,
    pub details_text: &'static str,
    pub next: &'static str,
    pub back: &'static str,
    pub try_title: &'static str,
    pub try_help: &'static str,
    pub one: &'static str,
    pub two: &'static str,
    pub cross: &'static str,
    pub pressed: &'static str,
    pub key_title: &'static str,
    pub key_help: &'static str,
    pub key_typing: &'static str,
    pub key_taken: &'static str,
    pub done: &'static str,
    pub open: &'static str,
    pub refused: &'static str,
    pub lost: &'static str,
    pub uneven: &'static str,
    pub less_calm: &'static str,
    pub more_calm: &'static str,
    pub twice: &'static str,
    pub twice_done: &'static str,
    pub no_key: &'static str,
    pub twice_now: &'static str,
    pub twice_again: &'static str,
    pub forget_double: &'static str,
    pub all_three: &'static str,
    pub without_calm: &'static str,
    pub with_calm: &'static str,
    pub calm_off_try: &'static str,
    pub close_up: &'static str,
    pub interrupted: &'static str,
    pub learn_title: &'static str,
    pub learn_first: &'static str,
    pub learn_off: &'static str,
    pub learn_on: &'static str,
    pub learn_startup: &'static str,
    pub finish: &'static str,
}

pub const ENGLISH: Words = Words {
    title: "Calm Pointer",
    on: "The calm is on.",
    off: "The calm is off.",
    switch_on: "Switch on",
    switch_off: "Switch off",
    how_calm: "How calm",
    level: "{} of 10",
    follow_again: "Follow the dot again",
    ignore_second: "Ignore accidental second clicks",
    start_with_windows: "Start with Windows",
    sounds: "Sounds for on and off",
    language: "Language",
    key_is: "On and off with the key: {}",
    change_key: "Change the key",
    quit: "Close the program",
    promise: "Closing this window does not switch the calm off. It does not treat anything. Nothing leaves this computer.",
    see_title: "Let us see how your hand moves.",
    see_help: "A round dot will move slowly. Follow it with the mouse as well as you can, for 20 seconds. You cannot do this wrong.",
    start: "Start",
    skip: "Skip",
    follow_title: "Follow the dot.",
    follow_help: "If you stop, the dot waits for you.",
    seconds_left: "{} seconds left",
    thread_title: "This is how your hand moved.",
    thread_legend: "Grey line: your hand. Blue line: the pointer with the calm.",
    steady: "Your pointer is quite steady. We can still hold it still while you click.",
    details: "Details",
    details_text: "{} beats a second, about {} pixels.",
    next: "Next",
    back: "Back",
    try_title: "Now try.",
    try_help: "Press the three buttons. In the box, the thin grey line is your hand and the thick blue line is the pointer.",
    one: "One",
    two: "Two",
    cross: "×",
    pressed: "Pressed",
    key_title: "Which key turns it on and off?",
    key_help: "Press the key now. At present it is: {}",
    key_typing: "That key is needed for typing. Try F8, Scroll Lock or Pause.",
    key_taken: "Another program uses that key. Try another one.",
    done: "Done",
    open: "Open",
    refused: "Windows did not let Calm Pointer reach the mouse.",
    lost: "Windows keeps taking the mouse away from Calm Pointer. Please start it again.",
    uneven: "Your hand moves in its own way. The calm can take off a part of it. Try it, and move the slider.",
    less_calm: "− less calm",
    more_calm: "+ more calm",
    twice: "I double-click",
    twice_done: "Thank you. Your double-click will get through.",
    no_key: "No key switches it on and off yet.",
    twice_now: "Now double-click here, as you do. Three times over.",
    twice_again: "{} of 3. Once more.",
    forget_double: "Forget my double-click",
    all_three: "You pressed all three, even the small one in the corner.",
    without_calm: "Try without the calm",
    with_calm: "Try with the calm",
    calm_off_try: "The calm is off for this try.",
    close_up: "Close up",
    interrupted: "We stopped, because another window came to the front.",
    learn_title: "Try your key now.",
    learn_first: "Press {} once.",
    learn_off: "Now it is off. Press {} again.",
    learn_on: "Now it is on. That is your key.",
    learn_startup: "Start with Windows",
    finish: "Finish",
};

pub const HINDI: Words = Words {
    title: "शांत पॉइंटर",
    on: "शांति चालू है।",
    off: "शांति बंद है।",
    switch_on: "चालू करें",
    switch_off: "बंद करें",
    how_calm: "कितनी शांति",
    level: "10 में से {}",
    follow_again: "बिंदु के पीछे फिर चलें",
    ignore_second: "ग़लती से हुए दूसरे क्लिक को न मानें",
    start_with_windows: "Windows के साथ शुरू हो",
    sounds: "चालू-बंद की आवाज़",
    language: "भाषा",
    key_is: "चालू और बंद करने की कुंजी: {}",
    change_key: "कुंजी बदलें",
    quit: "प्रोग्राम बंद करें",
    promise: "यह खिड़की बंद करने से शांति बंद नहीं होती। यह कोई इलाज नहीं है। कुछ भी इस कंप्यूटर से बाहर नहीं जाता।",
    see_title: "आइए देखें कि आपका हाथ कैसे चलता है।",
    see_help: "एक गोल बिंदु धीरे-धीरे चलेगा। 20 सेकंड तक, जितना हो सके, माउस से उसके पीछे चलें। इसमें कुछ ग़लत नहीं हो सकता।",
    start: "शुरू करें",
    skip: "छोड़ें",
    follow_title: "बिंदु के पीछे चलें।",
    follow_help: "आप रुकेंगे तो बिंदु आपका इंतज़ार करेगा।",
    seconds_left: "{} सेकंड बाकी",
    thread_title: "आपका हाथ ऐसे चला।",
    thread_legend: "धूसर रेखा: आपका हाथ। नीली रेखा: शांति के साथ पॉइंटर।",
    steady: "आपका पॉइंटर काफ़ी स्थिर है। क्लिक करते समय हम उसे फिर भी थामे रख सकते हैं।",
    details: "पूरी जानकारी",
    details_text: "हर सेकंड {} कंपन, लगभग {} पिक्सल।",
    next: "आगे",
    back: "पीछे",
    try_title: "अब आज़माइए।",
    try_help: "तीनों बटन दबाएँ। डिब्बे में पतली धूसर रेखा आपका हाथ है और मोटी नीली रेखा पॉइंटर।",
    one: "पहला",
    two: "दूसरा",
    cross: "×",
    pressed: "दब गया",
    key_title: "किस कुंजी से इसे चालू और बंद करें?",
    key_help: "अभी वह कुंजी दबाएँ। इस समय है: {}",
    key_typing: "वह कुंजी लिखने में काम आती है। F8, Scroll Lock या Pause आज़माएँ।",
    key_taken: "वह कुंजी कोई और प्रोग्राम इस्तेमाल करता है। दूसरी आज़माएँ।",
    done: "हो गया",
    open: "खोलें",
    refused: "Windows ने शांत पॉइंटर को माउस तक पहुँचने नहीं दिया।",
    lost: "Windows बार-बार माउस को शांत पॉइंटर से छीन रहा है। कृपया इसे दोबारा शुरू करें।",
    uneven: "आपका हाथ अपने ढंग से चलता है। शांति उसका कुछ हिस्सा कम कर सकती है। आज़माइए, और स्लाइडर हिलाइए।",
    less_calm: "− कम शांति",
    more_calm: "+ ज़्यादा शांति",
    twice: "मैं डबल-क्लिक करता/करती हूँ",
    twice_done: "धन्यवाद। आपका डबल-क्लिक अब पहुँचेगा।",
    no_key: "अभी कोई कुंजी इसे चालू-बंद नहीं करती।",
    twice_now: "अब यहाँ अपने ढंग से डबल-क्लिक करें। तीन बार।",
    twice_again: "3 में से {}। एक बार और।",
    forget_double: "मेरा डबल-क्लिक भूल जाएँ",
    all_three: "आपने तीनों दबा दिए, कोने वाला छोटा बटन भी।",
    without_calm: "बिना शांति के आज़माएँ",
    with_calm: "शांति के साथ आज़माएँ",
    calm_off_try: "इस बार शांति बंद है।",
    close_up: "पास से",
    interrupted: "हम रुक गए, क्योंकि दूसरी खिड़की सामने आ गई।",
    learn_title: "अब अपनी कुंजी आज़माइए।",
    learn_first: "{} एक बार दबाएँ।",
    learn_off: "अब बंद है। {} फिर दबाएँ।",
    learn_on: "अब चालू है। यही आपकी कुंजी है।",
    learn_startup: "Windows के साथ शुरू हो",
    finish: "पूरा हुआ",
};

pub fn words(language: Language) -> &'static Words {
    match language {
        Language::English => &ENGLISH,
        Language::Hindi => &HINDI,
    }
}

/// Fills each `{}` in turn.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (i, part) in parts.enumerate() {
        out += values.get(i).copied().unwrap_or_default();
        out += part;
    }
    out
}

/// The keys that may switch on and off. Whatever is chosen stops working in other programs, so none that is needed
/// for typing, for moving about in a page or for opening a menu.
pub fn key_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x13 => "Pause".into(),
        0x91 => "Scroll Lock".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_blanks() {
        let pairs = [
            (ENGLISH.level, HINDI.level),
            (ENGLISH.key_is, HINDI.key_is),
            (ENGLISH.seconds_left, HINDI.seconds_left),
            (ENGLISH.details_text, HINDI.details_text),
            (ENGLISH.key_help, HINDI.key_help),
            (ENGLISH.twice_again, HINDI.twice_again),
            (ENGLISH.learn_first, HINDI.learn_first),
            (ENGLISH.learn_off, HINDI.learn_off),
        ];
        for (en, hi) in pairs {
            assert_eq!(en.matches("{}").count(), hi.matches("{}").count(), "{en} / {hi}");
        }
    }

    #[test]
    fn blanks_are_filled_in_turn() {
        assert_eq!(fill("{} of {}", &["6", "10"]), "6 of 10");
        assert_eq!(fill("none", &["x"]), "none");
    }

    #[test]
    fn typing_keys_cannot_be_taken() {
        // Letters, digits, space, Enter, Tab, Esc, Backspace, the arrows, Page Up and Down, End, Home, Insert, Menu.
        for vk in [0x41, 0x30, 0x20, 0x0D, 0x09, 0x1B, 0x08, 0x25, 0x21, 0x22, 0x23, 0x24, 0x2D, 0x5D] {
            assert_eq!(key_name(vk), None);
        }
        assert_eq!(key_name(0x77).as_deref(), Some("F8"));
    }
}
